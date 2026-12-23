#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <time.h>
#include <string.h>

static size_t allocations;
void *__real_malloc(size_t);
void *__real_realloc(void *, size_t);
void *__wrap_malloc(size_t n) {
    allocations++;
    return __real_malloc(n);
}
void *__wrap_realloc(void *p, size_t n) {
    allocations++;
    return __real_realloc(p, n);
}

static size_t bench_c(size_t n) {
    size_t x = 1;
    for (size_t i = 0; i < n; i++) x = x * 1664525 + 1013904223;
    return x;
}

#define DECL(name) extern size_t bench_##name(size_t);
#define ENTRY(name) {#name, bench_##name},
#define NAMES(F) F(direct) F(generic) F(dynamic) F(indirect) F(table) F(empty) F(capture) F(option) F(result) F(box) F(hand) F(grow) F(chain) F(rust) F(c)
NAMES(DECL)
static const struct {const char *name; size_t (*fn)(size_t);} kernels[] = {NAMES(ENTRY)};

static uint64_t now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * UINT64_C(1000000000) + ts.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    const size_t n = strtoul(argv[2], NULL, 10);
    for (size_t i = 0; i < sizeof kernels / sizeof kernels[0]; i++) {
        if (strcmp(argv[1], kernels[i].name)) continue;
        size_t warmup = kernels[i].fn(n);
        allocations = 0;
        uint64_t start = now();
        size_t result = kernels[i].fn(n);
        uint64_t ns = now() - start;
        if (warmup != result) abort();
        printf("%zu %zu %zu\n", (size_t)ns, result, allocations);
        return 0;
    }
    return 1;
}
