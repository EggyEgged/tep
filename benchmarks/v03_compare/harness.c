#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

extern size_t bench_work(size_t, size_t);
static size_t calls;
void *__real_realloc(void *, size_t);
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);

void *__wrap_realloc(void *p, size_t n) {
    ++calls;
    return __real_realloc(p, n);
}
void *__wrap_malloc(size_t n) {
    ++calls;
    return __real_malloc(n);
}
void *__wrap_calloc(size_t count, size_t size) {
    ++calls;
    return __real_calloc(count, size);
}
static uint64_t now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return (uint64_t)ts.tv_sec * UINT64_C(1000000000) + (uint64_t)ts.tv_nsec;
}
int main(int argc, char **argv) {
    if (argc != 4) return 1;
    size_t which = strtoul(argv[1], NULL, 10);
    size_t items = strtoul(argv[2], NULL, 10);
    size_t expected = strtoul(argv[3], NULL, 10);
    size_t warm = bench_work(which, items);
    if (warm != expected) {
        fprintf(stderr, "warmup mismatch which=%zu got=%zu expected=%zu\n", which, warm, expected);
        return 2;
    }
    calls = 0;
    uint64_t start = now();
    size_t result = bench_work(which, items);
    uint64_t elapsed = now() - start;
    if (result != expected) {
        fprintf(stderr, "run mismatch which=%zu got=%zu expected=%zu\n", which, result, expected);
        return 3;
    }
    printf("%zu %zu\n", (size_t)elapsed, calls);
    return 0;
}
