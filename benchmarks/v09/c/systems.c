// Successful operations on a Linux host. Failed OS calls invalidate a sample.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <pthread.h>
#include <spawn.h>
#include <sqlite3.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

typedef uint64_t U;
#define check(expr)                                                                                \
    do {                                                                                           \
        if (!(expr)) {                                                                             \
            fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #expr);                             \
            abort();                                                                               \
        }                                                                                          \
    } while (0)

static void *identity(void *arg) { return arg; }
static U spawn_join(U n, U seed) {
    U sum = 0;
    for (U i = 0; i < n; i++) {
        U x = seed + i;
        pthread_t id;
        void *ret;
        check(!pthread_create(&id, NULL, identity, &x));
        check(!pthread_join(id, &ret));
        sum += *(U *)ret;
    }
    return sum;
}

typedef struct {
    pthread_mutex_t lock;
    U n, seed, sum;
    _Atomic U atomic_sum;
} Counter;
static void *add_locked(void *ctx) {
    Counter *c = ctx;
    for (U i = 0; i < c->n; i++) {
        check(!pthread_mutex_lock(&c->lock));
        c->sum += c->seed + i;
        check(!pthread_mutex_unlock(&c->lock));
    }
    return NULL;
}
static void *add_atomic(void *ctx) {
    Counter *c = ctx;
    for (U i = 0; i < c->n; i++)
        atomic_fetch_add_explicit(&c->atomic_sum, c->seed + i, memory_order_acq_rel);
    return NULL;
}
static U counters(U which, U n, U seed) {
    Counter c = {.lock = PTHREAD_MUTEX_INITIALIZER, .n = n, .seed = seed};
    void *(*worker)(void *) = which == 3 ? add_atomic : add_locked;
    pthread_t thread;
    if (which != 1)
        check(!pthread_create(&thread, NULL, worker, &c));
    worker(&c);
    if (which != 1)
        check(!pthread_join(thread, NULL));
    check(!pthread_mutex_destroy(&c.lock));
    return which == 3 ? atomic_load_explicit(&c.atomic_sum, memory_order_acquire) : c.sum;
}
static U rw_sum(U n, U seed) {
    pthread_rwlock_t lock = PTHREAD_RWLOCK_INITIALIZER;
    U sum = 0, cell = 0;
    for (U i = 0; i < n; i++) {
        check(!pthread_rwlock_wrlock(&lock));
        cell = seed + i;
        check(!pthread_rwlock_unlock(&lock));
        check(!pthread_rwlock_rdlock(&lock));
        sum += cell;
        check(!pthread_rwlock_unlock(&lock));
    }
    check(!pthread_rwlock_destroy(&lock));
    return sum;
}

typedef struct {
    U n, seed, sent, read, ring[64];
    pthread_mutex_t lock;
    pthread_cond_t data, room;
} Channel;
static void *producer(void *ctx) {
    Channel *q = ctx;
    for (U i = 0; i < q->n; i++) {
        check(!pthread_mutex_lock(&q->lock));
        while (q->sent - q->read == 64)
            check(!pthread_cond_wait(&q->room, &q->lock));
        q->ring[q->sent++ % 64] = q->seed + i;
        check(!pthread_cond_signal(&q->data));
        check(!pthread_mutex_unlock(&q->lock));
    }
    return NULL;
}
static U channel_sum(U n, U seed) {
    Channel q = {.n = n,
                 .seed = seed,
                 .lock = PTHREAD_MUTEX_INITIALIZER,
                 .data = PTHREAD_COND_INITIALIZER,
                 .room = PTHREAD_COND_INITIALIZER};
    pthread_t t;
    check(!pthread_create(&t, NULL, producer, &q));
    U sum = 0;
    for (U i = 0; i < n; i++) {
        check(!pthread_mutex_lock(&q.lock));
        while (q.sent == q.read)
            check(!pthread_cond_wait(&q.data, &q.lock));
        sum += q.ring[q.read++ % 64] * (i + 1);
        check(!pthread_cond_signal(&q.room));
        check(!pthread_mutex_unlock(&q.lock));
    }
    check(!pthread_join(t, NULL));
    check(!pthread_cond_destroy(&q.data));
    check(!pthread_cond_destroy(&q.room));
    check(!pthread_mutex_destroy(&q.lock));
    return sum;
}

// A batch queue with two persistent workers. Each job owns one result slot.
typedef struct {
    U input, output;
} Job;
typedef struct {
    _Atomic U head;
    U n;
    Job *jobs;
} Queue;
static void *pool_worker(void *ctx) {
    Queue *q = ctx;
    for (;;) {
        U idx = atomic_fetch_add_explicit(&q->head, 1, memory_order_relaxed);
        if (idx >= q->n)
            break;
        Job *j = &q->jobs[idx];
        j->output = j->input * j->input;
    }
    return NULL;
}
static U pool_sum(U n, U seed) {
    Queue q = {.n = n, .jobs = malloc((n + 1) * sizeof(Job))};
    check(q.jobs);
    for (U i = 0; i < n; i++)
        q.jobs[i].input = seed + i;
    pthread_t threads[2];
    for (int i = 0; i < 2; i++)
        check(!pthread_create(&threads[i], NULL, pool_worker, &q));
    for (int i = 0; i < 2; i++)
        check(!pthread_join(threads[i], NULL));
    U sum = 0;
    for (U i = 0; i < n; i++)
        sum += q.jobs[i].output;
    free(q.jobs);
    return sum;
}

typedef struct {
    U *data, n, sum;
    int sort;
} Chunk;
static int cmp(const void *a, const void *b) {
    U x = *(const U *)a, y = *(const U *)b;
    return (x > y) - (x < y);
}
static void *process_chunk(void *ctx) {
    Chunk *chunk = ctx;
    U *data = chunk->data, sum = 0;
    if (chunk->sort)
        qsort(data, chunk->n, sizeof(U), cmp);
    else
        for (U i = 0; i < chunk->n; i++)
            sum += data[i] * data[i];
    chunk->sum = sum;
    return NULL;
}
static U parallel(U n, U seed, U workers, int sort) {
    U *data = malloc((n + 1) * sizeof(U));
    check(data);
    for (U i = 0; i < n; i++)
        data[i] = ((seed + i) * 37) % 1009;
    Chunk chunks[4];
    pthread_t threads[4];
    for (U i = 0; i < workers; i++) {
        U begin = n * i / workers;
        chunks[i] = (Chunk){data + begin, n * (i + 1) / workers - begin, 0, sort};
        check(!pthread_create(&threads[i], NULL, process_chunk, &chunks[i]));
    }
    U sum = 0;
    for (U i = 0; i < workers; i++) {
        check(!pthread_join(threads[i], NULL));
        sum += chunks[i].sum;
    }
    if (sort) {
        U mid = n / 2, a = 0, b = mid;
        U *merged = malloc((n + 1) * sizeof(U));
        check(merged);
        for (U i = 0; i < n; i++)
            merged[i] = (b == n || (a < mid && data[a] <= data[b])) ? data[a++] : data[b++];
        for (U i = 0; i < n; i++)
            sum += (i + 1) * merged[i];
        free(merged);
    }
    free(data);
    return sum;
}

// Single-threaded cooperative executor. A pending step reschedules the
// suspended continuation at the back of the runnable queue.
typedef struct Future Future;
struct Future {
    U seed, index, count, sum;
    int (*poll)(Future *);
    Future *next;
};
static int poll_increment(Future *f) {
    if (f->index > 0)
        f->sum += f->seed + f->index - 1;
    return f->index++ == f->count;
}
static U schedule(U count, U steps, U seed) {
    Future *tasks = calloc(count + 1, sizeof(Future)), *head = NULL, *tail = NULL;
    check(tasks);
    for (U i = 0; i < count; i++) {
        Future *f = &tasks[i];
        f->seed = seed + i;
        f->count = steps;
        f->poll = poll_increment;
        if (tail)
            tail->next = f;
        else
            head = f;
        tail = f;
    }
    U sum = 0;
    while (head) {
        Future *f = head;
        head = head->next;
        if (!head)
            tail = NULL;
        f->next = NULL;
        if (f->poll(f))
            sum += f->sum;
        else {
            if (tail)
                tail->next = f;
            else
                head = f;
            tail = f;
        }
    }
    free(tasks);
    return sum;
}

typedef struct Token {
    _Atomic int cancelled;
    struct Token *parent;
} Token;
static int is_cancelled(Token *t) {
    for (; t; t = t->parent)
        if (atomic_load_explicit(&t->cancelled, memory_order_acquire))
            return 1;
    return 0;
}
static void *cancel_parent(void *ctx) {
    Token *parent = ctx;
    atomic_store_explicit(&parent->cancelled, 1, memory_order_release);
    return NULL;
}
static U cancellation(U n, U seed) {
    Token parent = {0};
    Token *children = calloc(n + 1, sizeof(Token));
    check(children);
    for (U i = 0; i < n; i++) {
        atomic_init(&children[i].cancelled, 0);
        children[i].parent = &parent;
        check(!is_cancelled(&children[i]));
    }
    pthread_t worker;
    check(!pthread_create(&worker, NULL, cancel_parent, &parent));
    check(!pthread_join(worker, NULL));
    U sum = 0;
    for (U i = 0; i < n; i++) {
        check(is_cancelled(&children[i]));
        sum += seed + i;
    }
    free(children);
    return sum;
}

static char *temporary(int directory) {
    char *name = NULL;
    const char *dir = getenv("TMPDIR");
    check(asprintf(&name, "%s/tep09_XXXXXX", dir && *dir ? dir : "/tmp") > 0);
    if (directory)
        check(mkdtemp(name));
    else {
        int fd = mkstemp(name);
        check(fd >= 0 && !close(fd));
    }
    return name;
}
static U file_sum(U n, U seed, int lines) {
    char *path = temporary(0);
    FILE *out = fopen(path, "wb");
    check(out);
    if (lines) {
        for (U i = 0; i < n; i++)
            check(fputs("abcdefghijklmno\n", out) >= 0);
    } else {
        unsigned char *bytes = malloc(n + 1);
        check(bytes);
        for (U i = 0; i < n; i++)
            bytes[i] = (unsigned char)(seed + i);
        check(fwrite(bytes, 1, n, out) == n);
        free(bytes);
    }
    check(!fclose(out));
    FILE *in = fopen(path, "rb");
    check(in);
    U sum = 0;
    if (lines) {
        char *line = NULL;
        size_t cap = 0;
        ssize_t len;
        while ((len = getline(&line, &cap, in)) > 0) {
            check(line[len - 1] == '\n');
            sum += seed + len - 1;
        }
        check(feof(in));
        free(line);
    } else {
        unsigned char *bytes = malloc(n + 1);
        check(bytes && fread(bytes, 1, n, in) == n);
        for (U i = 0; i < n; i++)
            sum += bytes[i];
        free(bytes);
    }
    check(!fclose(in) && !unlink(path));
    free(path);
    return sum;
}
static U directory_sum(U n, U seed) {
    char *path = temporary(1);
    DIR *dir = opendir(path);
    check(dir);
    int dfd = dirfd(dir);
    for (U i = 0; i < n; i++) {
        char name[64];
        snprintf(name, sizeof(name), "%" PRIu64 "-%" PRIu64, seed, i);
        int fd = openat(dfd, name, O_CREAT | O_EXCL | O_WRONLY, 0600);
        check(fd >= 0 && !close(fd));
    }
    check(!closedir(dir));
    dir = opendir(path);
    check(dir);
    dfd = dirfd(dir);
    U sum = 0;
    for (;;) {
        errno = 0;
        struct dirent *e = readdir(dir);
        if (!e) {
            check(!errno);
            break;
        }
        if (e->d_name[0] != '.')
            sum += strlen(e->d_name);
    }
    for (U i = 0; i < n; i++) {
        char name[64];
        snprintf(name, sizeof(name), "%" PRIu64 "-%" PRIu64, seed, i);
        check(!unlinkat(dfd, name, 0));
    }
    check(!closedir(dir) && !rmdir(path));
    free(path);
    return sum;
}

static int bound_socket(int type, struct sockaddr_in *addr) {
    int s = socket(AF_INET, type, 0);
    *addr = (struct sockaddr_in){.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t len = sizeof(*addr);
    check(s >= 0 && !bind(s, (struct sockaddr *)addr, len) &&
          !getsockname(s, (struct sockaddr *)addr, &len));
    return s;
}
static U echo_sum(U n, U seed, int udp) {
    struct sockaddr_in dest, back;
    int server = bound_socket(udp ? SOCK_DGRAM : SOCK_STREAM, &dest);
    int client;
    if (udp)
        client = bound_socket(SOCK_DGRAM, &back);
    else {
        int listener = server;
        check(!listen(listener, 1));
        client = socket(AF_INET, SOCK_STREAM, 0);
        check(client >= 0 && !connect(client, (struct sockaddr *)&dest, sizeof(dest)));
        server = accept(listener, NULL, NULL);
        check(server >= 0 && !close(listener));
    }
    U sum = 0;
    for (U i = 0; i < n; i++) {
        unsigned char b = seed + i;
        if (udp)
            check(sendto(client, &b, 1, 0, (struct sockaddr *)&dest, sizeof(dest)) == 1);
        else
            check(send(client, &b, 1, 0) == 1);
        check(recv(server, &b, 1, 0) == 1);
        if (udp)
            check(sendto(server, &b, 1, 0, (struct sockaddr *)&back, sizeof(back)) == 1);
        else
            check(send(server, &b, 1, 0) == 1);
        check(recv(client, &b, 1, 0) == 1);
        sum += b;
    }
    check(!close(client) && !close(server));
    return sum;
}
static U sql_sum(U n, U seed) {
    sqlite3 *db = NULL;
    sqlite3_stmt *s = NULL;
    check(sqlite3_open(":memory:", &db) == SQLITE_OK);
    check(!sqlite3_prepare_v2(db, "CREATE TABLE t(x INTEGER)", -1, &s, NULL));
    check(sqlite3_step(s) == SQLITE_DONE && !sqlite3_finalize(s));
    check(!sqlite3_prepare_v2(db, "INSERT INTO t VALUES (?)", -1, &s, NULL));
    for (U i = 0; i < n; i++) {
        check(!sqlite3_bind_int64(s, 1, seed + i));
        check(sqlite3_step(s) == SQLITE_DONE);
        check(!sqlite3_reset(s));
    }
    check(!sqlite3_finalize(s));
    check(!sqlite3_prepare_v2(db, "SELECT SUM(x) FROM t", -1, &s, NULL));
    check(sqlite3_step(s) == SQLITE_ROW);
    U sum = sqlite3_column_int64(s, 0);
    check(!sqlite3_finalize(s) && !sqlite3_close(db));
    return sum;
}
static U process_sum(U n, U seed) {
    U sum = 0;
    char *args[] = {"/bin/true", NULL};
    for (U i = 0; i < n; i++) {
        pid_t pid;
        int status;
        check(!posix_spawn(&pid, args[0], NULL, NULL, args, environ));
        check(waitpid(pid, &status, 0) == pid && WIFEXITED(status) && !WEXITSTATUS(status));
        sum += seed + i;
    }
    return sum;
}

static void token(const char *start, const char *end) {
    check(start < end);
    for (const char *p = start; p < end; ++p) {
        unsigned char c = *p;
        check((c >= '0' && c <= '9') || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
              strchr("!#$%&'*+-.^_`|~", c));
    }
}

// In-place parser for the valid ASCII HTTP/1.1 GET corpus.
static U parse_request(char *text) {
    char *target = strchr(text, ' ');
    check(target && target > text && target[1] == '/');
    token(text, target);
    char *version = strchr(++target, ' ');
    check(version && !strncmp(version, " HTTP/1.1\r\n", 11));
    for (const char *p = target; p < version; ++p)
        check((unsigned char)*p > 32 && *p != 127);
    U size = version - target;
    char *line = version + 11;
    int seen = 0, count = 0;
    while (*line != '\r') {
        char *end = strstr(line, "\r\n");
        check(end);
        *end = 0;
        char *value = strchr(line, ':');
        check(value && value > line);
        check(++count <= 100);
        token(line, value);
        *value++ = 0;
        while (*value == ' ' || *value == '\t')
            value++;
        char *last = end;
        while (last > value && (last[-1] == ' ' || last[-1] == '\t'))
            *--last = 0;
        for (const char *p = value; p < last; ++p)
            check(((unsigned char)*p >= 32 && *p != 127) || *p == '\t');
        if (!(seen & 1) && !strcasecmp(line, "Host")) {
            size += strlen(value);
            seen |= 1;
        }
        if (!(seen & 2) && !strcasecmp(line, "Connection")) {
            size += strlen(value);
            seen |= 2;
        }
        line = end + 2;
    }
    check(!strcmp(line, "\r\n") && seen == 3);
    return size;
}
static U http_sum(U n, U seed) {
    U sum = 0;
    for (U i = 0; i < n; i++) {
        char req[256];
        int len = snprintf(
            req, sizeof(req),
            "GET /items/%" PRIu64
            "?a=2 HTTP/1.1\r\nHost: localhost\r\nAccept: text/plain\r\nConnection: close\r\n\r\n",
            seed + i);
        check(len > 0 && (size_t)len < sizeof(req));
        sum += parse_request(req);
    }
    return sum;
}

U systems(U which, U n, U seed) {
    switch (which) {
    case 0:
        return spawn_join(n, seed);
    case 1:
    case 3:
    case 21:
        return counters(which, n, seed);
    case 2:
        return rw_sum(n, seed);
    case 4:
        return channel_sum(n, seed);
    case 5:
        return pool_sum(n, seed);
    case 6:
    case 7:
    case 8:
        return parallel(n, seed, 1u << (which - 6), 0);
    case 9:
        return parallel(n, seed, 2, 1);
    case 10:
        return schedule(n, 1, seed);
    case 11:
        return cancellation(n, seed);
    case 12:
    case 13:
        return file_sum(n, seed, which == 12);
    case 14:
        return directory_sum(n, seed);
    case 15:
    case 16:
        return echo_sum(n, seed, which == 16);
    case 17:
        return sql_sum(n, seed);
    case 18:
        return process_sum(n, seed);
    case 19:
        return http_sum(n, seed);
    case 20:
        return schedule(1, n, seed);
    default:
        abort();
    }
}
