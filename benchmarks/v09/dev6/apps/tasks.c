// Shared SQLite control for the two loopback servers. The timed request
// domain is POST of {"title":...} and GET by the returned positive id.
#include <pthread.h>
#include <sqlite3.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static sqlite3 *db;
static sqlite3_stmt *create_stmt, *read_stmt;
static pthread_mutex_t gate = PTHREAD_MUTEX_INITIALIZER;
static void checked(int rc) {
  if (rc != SQLITE_OK) {
    fprintf(stderr, "SQLite failure %d\n", rc);
    abort();
  }
}
void tasks_open(void) {
  checked(sqlite3_open(":memory:", &db));
  checked(sqlite3_exec(db,
                       "CREATE TABLE tasks(id INTEGER PRIMARY KEY, title TEXT "
                       "NOT NULL, ts TEXT NOT NULL)",
                       NULL, NULL, NULL));
  checked(sqlite3_prepare_v2(
      db,
      "INSERT INTO tasks(title,ts) SELECT "
      "trim(json_extract(?1,'$.title')),strftime('%Y-%m-%dT%H:%M:%SZ','now') "
      "WHERE CASE WHEN json_valid(?1) THEN json_type(?1,'$.title')='text' AND "
      "length(trim(json_extract(?1,'$.title'))) BETWEEN 1 AND 200 ELSE 0 END",
      -1, &create_stmt, NULL));
  checked(sqlite3_prepare_v2(
      db,
      "SELECT "
      "json_object('id',id,'title',title,'description','','status','open',"
      "'priority','medium','due_date',NULL,'created_at',ts,'updated_at',ts) "
      "FROM tasks WHERE id=?1",
      -1, &read_stmt, NULL));
}
void tasks_close(void) {
  checked(sqlite3_finalize(create_stmt));
  checked(sqlite3_finalize(read_stmt));
  checked(sqlite3_close(db));
}
int tasks_request(const char *request, const char *body, size_t n, char *out,
                  size_t cap) {
  int create = !strcmp(request, "POST /tasks HTTP/1.1");
  long long id = 0;
  int consumed = 0;
  if (!create &&
      (sscanf(request, "GET /tasks/%lld HTTP/1.1%n", &id, &consumed) != 1 ||
       !consumed || request[consumed] || id <= 0))
    abort();
  if (n > 4096 || pthread_mutex_lock(&gate))
    abort();
  int code = 200;
  if (create) {
    checked(sqlite3_bind_text(create_stmt, 1, body, (int)n, SQLITE_STATIC));
    if (sqlite3_step(create_stmt) != SQLITE_DONE)
      abort();
    checked(sqlite3_reset(create_stmt));
    checked(sqlite3_clear_bindings(create_stmt));
    if (!sqlite3_changes(db)) {
      code = 400;
      snprintf(out, cap, "%s",
               "{\"error\":\"title must not be empty\",\"code\":400}");
    } else {
      id = sqlite3_last_insert_rowid(db);
      code = 201;
    }
  }
  if (code != 400) {
    checked(sqlite3_bind_int64(read_stmt, 1, id));
    int rc = sqlite3_step(read_stmt);
    if (rc == SQLITE_ROW) {
      const unsigned char *row = sqlite3_column_text(read_stmt, 0);
      size_t bytes = sqlite3_column_bytes(read_stmt, 0);
      if (!row || bytes >= cap)
        abort();
      memcpy(out, row, bytes + 1);
    } else if (rc == SQLITE_DONE) {
      code = 404;
      snprintf(out, cap, "%s", "{\"error\":\"task not found\",\"code\":404}");
    } else
      abort();
    checked(sqlite3_reset(read_stmt));
  }
  if (pthread_mutex_unlock(&gate))
    abort();
  return code;
}
