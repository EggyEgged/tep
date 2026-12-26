#define _GNU_SOURCE
#include <glib.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <yyjson.h>

#define CHECK(expr)                                                            \
  do {                                                                         \
    if (!(expr)) {                                                             \
      fprintf(stderr, "failed at %d\n", __LINE__);                             \
      abort();                                                                 \
    }                                                                          \
  } while (0)
static size_t n, mode;
static GHashTable *store;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
typedef struct {
  size_t index, sum;
  char *text;
  GHashTable *counts;
} Worker;

static size_t hash_bytes(const char *data, size_t length) {
  size_t x = 0;
  for (size_t i = 0; i < length; i++)
    x = x * 257 + (unsigned char)data[i];
  return x;
}
static size_t lines(const char *path) {
  FILE *f = fopen(path, "r");
  CHECK(f);
  size_t cap = 0, index = 0, total = 0;
  char *line = NULL;
  ssize_t len;
  while ((len = getline(&line, &cap, f)) >= 0) {
    if (len && line[len - 1] == '\n') {
      --len;
      if (len && line[len - 1] == '\r')
        --len;
    }
    CHECK(len <= 8192 && g_utf8_validate(line, len, NULL));
    index++;
    if (mode == 1)
      total += hash_bytes(line, len) ^ index;
    else if (memmem(line, len, "needle", 6))
      total += index;
  }
  CHECK(feof(f) && !ferror(f) && !fclose(f));
  free(line);
  return total;
}
static size_t numeric(size_t seed) {
  size_t *a = malloc(n * sizeof *a), *b = malloc(n * sizeof *b);
  CHECK(a && b);
  for (size_t i = 0; i < n; i++)
    a[i] = b[i] = (i * 73 + seed) % 1009;
  for (int round = 0; round < 16; round++) {
    for (size_t i = 2; i < n - 2; i++)
      b[i] = (a[i - 2] + a[i - 1] + a[i] * 4 + a[i + 1] + a[i + 2]) / 8;
    size_t *tmp = a;
    a = b;
    b = tmp;
  }
  size_t total = 0;
  for (size_t i = 0; i < n; i++)
    total += (i + 1) * a[i];
  free(a);
  free(b);
  return total;
}
static void increment(GHashTable *map, void *key, size_t amount) {
  size_t count = GPOINTER_TO_SIZE(g_hash_table_lookup(map, key));
  g_hash_table_insert(map, key, GSIZE_TO_POINTER(count + amount));
}
// Fixture grammar is nonempty decimal fields separated by comma or LF.
static size_t csv(const char *s, size_t len) {
  size_t col = 1, sum = 0, number = 0, digits = 0;
  for (size_t i = 0; i < len; i++) {
    unsigned c = (unsigned char)s[i];
    if (c - '0' < 10) {
      number = number * 10 + c - '0';
      digits++;
    } else {
      CHECK(digits && (c == ',' || c == '\n'));
      sum += number * col;
      digits = number = 0;
      col = c == ',' ? col + 1 : 1;
    }
  }
  return sum + number * col;
}
static void *run(void *arg) {
  Worker *w = arg;
  if (mode == 5)
    w->sum = numeric(w->index);
  else if (mode == 6) {
    for (size_t i = 0; i < n; i++) {
      size_t key = (i * 37 + w->index) % 4093;
      CHECK(!pthread_mutex_lock(&lock));
      increment(store, GSIZE_TO_POINTER(key), 1);
      CHECK(!pthread_mutex_unlock(&lock));
    }
  } else {
    char name[64];
    snprintf(name, sizeof name, "shard-%zu", w->index);
    if (mode < 2) {
      w->sum = lines(name);
      return NULL;
    }
    gsize size;
    CHECK(g_file_get_contents(name, &w->text, &size, NULL));
    if (mode == 2) {
      yyjson_doc *doc = yyjson_read(w->text, size, 0);
      CHECK(doc);
      yyjson_val *arr = yyjson_doc_get_root(doc), *item;
      CHECK(yyjson_is_arr(arr));
      size_t i, max;
      yyjson_arr_foreach(arr, i, max, item) {
        CHECK(yyjson_is_uint(item));
        w->sum += (i + 1) * yyjson_get_uint(item);
      }
      yyjson_doc_free(doc);
    } else if (mode == 3)
      w->sum = csv(w->text, size);
    else {
      CHECK(g_utf8_validate(w->text, size, NULL));
      for (size_t i = 0; i < size; i++)
        w->text[i] = g_ascii_tolower(w->text[i]);
      w->counts = g_hash_table_new(g_str_hash, g_str_equal);
      char *cur = w->text, *word;
      while ((word = strsep(&cur, " \t\r\n\v\f")))
        if (*word)
          increment(w->counts, word, 1);
    }
  }
  return NULL;
}
static size_t ring[64], used;
static pthread_cond_t space = PTHREAD_COND_INITIALIZER,
                      ready = PTHREAD_COND_INITIALIZER;
static void *produce(void *arg) {
  (void)arg;
  for (size_t i = 0; i < n; i++) {
    CHECK(!pthread_mutex_lock(&lock));
    while (used == 64)
      CHECK(!pthread_cond_wait(&space, &lock));
    ring[i % 64] = i * 37 % 1009;
    if (used++ == 0)
      CHECK(!pthread_cond_signal(&ready));
    CHECK(!pthread_mutex_unlock(&lock));
  }
  return NULL;
}
static size_t pipeline(void) {
  pthread_t thread;
  CHECK(!pthread_create(&thread, NULL, produce, NULL));
  size_t sum = 0;
  for (size_t i = 0; i < n; i++) {
    CHECK(!pthread_mutex_lock(&lock));
    while (!used)
      CHECK(!pthread_cond_wait(&ready, &lock));
    sum += (i + 1) * ring[i % 64];
    if (used-- == 64)
      CHECK(!pthread_cond_signal(&space));
    CHECK(!pthread_mutex_unlock(&lock));
  }
  CHECK(!pthread_join(thread, NULL));
  return sum;
}
int main(int argc, char **argv) {
  CHECK(argc == 4);
  mode = strtoul(argv[1], NULL, 10);
  size_t lanes = strtoul(argv[2], NULL, 10);
  n = strtoul(argv[3], NULL, 10);
  CHECK(mode <= 7 && lanes && lanes <= 64 && n >= 4 && n <= 10000000);
  if (mode == 7) {
    printf("%zu\n", pipeline());
    return 0;
  }
  if (mode == 6)
    store = g_hash_table_new(g_direct_hash, g_direct_equal);
  if (mode == 4)
    store = g_hash_table_new(g_str_hash, g_str_equal);
  Worker w[64] = {0};
  pthread_t workers[64];
  for (size_t i = 0; i < lanes; i++) {
    w[i].index = i;
    CHECK(!pthread_create(&workers[i], NULL, run, &w[i]));
  }
  size_t sum = 0;
  GHashTableIter iter;
  gpointer key, val;
  for (size_t i = 0; i < lanes; i++) {
    CHECK(!pthread_join(workers[i], NULL));
    sum += (i + 1) * w[i].sum;
    if (mode == 4) {
      g_hash_table_iter_init(&iter, w[i].counts);
      while (g_hash_table_iter_next(&iter, &key, &val))
        increment(store, key, GPOINTER_TO_SIZE(val));
      g_hash_table_unref(w[i].counts);
    }
  }
  if (store) {
    g_hash_table_iter_init(&iter, store);
    while (g_hash_table_iter_next(&iter, &key, &val)) {
      size_t weight =
          mode == 4 ? hash_bytes(key, strlen(key)) : GPOINTER_TO_SIZE(key) + 1;
      size_t count = GPOINTER_TO_SIZE(val);
      sum += weight * count * count;
    }
    g_hash_table_unref(store);
  }
  for (size_t i = 0; i < lanes; i++)
    g_free(w[i].text);
  printf("%zu\n", sum);
}
