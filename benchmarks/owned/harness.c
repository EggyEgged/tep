#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

extern size_t bench_owned(size_t, size_t);
static size_t calls;
void *__real_realloc(void *, size_t);
void *__real_malloc(size_t);
void *__wrap_realloc(void *p, size_t n) {
    ++calls;
    return __real_realloc(p, n);
}
void *__wrap_malloc(size_t n) {
    ++calls;
    return __real_malloc(n);
}
static uint64_t now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * UINT64_C(1000000000) + ts.tv_nsec;
}
int main(int argc, char **argv) {
    if (argc != 3) return 1;
    size_t n = strtoul(argv[1], NULL, 10), limit = strtoul(argv[2], NULL, 10);
    size_t expected = limit * (limit - 1) / 2;
    if (bench_owned(n, limit) != expected) return 2;
    calls = 0;
    uint64_t start = now();
    size_t result = bench_owned(n, limit);
    uint64_t elapsed = now() - start;
    if (result != expected || calls != 1) return 3;
    printf("%zu %zu\n", (size_t)elapsed, calls);
}
