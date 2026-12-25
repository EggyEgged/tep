#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

extern int64_t wide_sum(const int32_t *, size_t, int64_t);

static uint64_t now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return t.tv_sec * UINT64_C(1000000000) + t.tv_nsec;
}

// Keep initialization, the independent reference and two warmups out of
// the measurement. The kernel lives in another object with no link-time IR.
int main(int argc, char **argv) {
    if (argc != 5) return 2;
    size_t n = strtoull(argv[1], NULL, 10), reps = strtoull(argv[2], NULL, 10);
    size_t offset = strtoull(argv[3], NULL, 10);
    uint32_t state = strtoul(argv[4], NULL, 10);
    if (!reps || n > (1u << 24) || offset >= 16) return 2;
    void *mem = NULL;
    if (posix_memalign(&mem, 64, (n + 16) * sizeof(int32_t))) return 2;
    int32_t *data = (int32_t *)mem + offset;
    int64_t expected = 0;
    uint64_t start = now();
    for (size_t i = 0; i < n; ++i) {
        state = state * 1664525u + 1013904223u;
        data[i] = (int32_t)((int64_t)state + INT32_MIN);
        expected += data[i];
    }
    uint64_t init = now() - start;
    for (int i = 0; i < 2; ++i)
        if (wide_sum(data, n, 0) != expected) return 3;
    uint64_t check = 0;
    start = now();
    for (size_t i = 0; i < reps; ++i) check += (uint64_t)wide_sum(data, n, 0);
    uint64_t ns = now() - start;
    free(mem);
    if (check != reps * (uint64_t)expected) return 4;
    printf("%" PRIu64 " %" PRIu64 " %" PRId64 "\n", ns, init, expected);
}
