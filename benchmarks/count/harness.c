#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

int32_t tep_count_byte(const uint8_t *, size_t, uint8_t, size_t *);
_Noreturn void tep_rt_panic(const char *site, const char *msg, size_t len) {
    (void)site; (void)msg; (void)len;
    abort();
}
static unsigned long allocations;
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
void *__real_realloc(void *, size_t);
void *__wrap_malloc(size_t n) { ++allocations; return __real_malloc(n); }
void *__wrap_calloc(size_t n, size_t s) { ++allocations; return __real_calloc(n,s); }
void *__wrap_realloc(void *p, size_t n) { ++allocations; return __real_realloc(p,n); }

static uint64_t now_ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

static long peak_kib(void) {
    FILE *f = fopen("/proc/self/status", "r");
    if (!f) abort();
    char line[256];
    long peak = 0;
    while (fgets(line, sizeof line, f)) {
        if (sscanf(line,"VmHWM: %ld kB", &peak) == 1) break;
    }
    fclose(f);
    return peak;
}

static uint8_t data[8 * 1024 * 1024];
int main(int argc, char **argv) {
    if (argc == 1) return 0;
    size_t len = strtoul(argv[1], NULL, 10);
    assert(len && len <= sizeof data);
    uint32_t state = 37;
    size_t expected = 0;
    for (size_t i = 0; i < len; ++i) {
        state = state * 1664525u + 1013904223u;
        data[i] = (uint8_t)(state >> 24);
        expected += data[i] == 42;
    }
    size_t n = 99;
    assert(tep_count_byte(NULL, 0, 42, &n) == 0 && n == 0);
    assert(tep_count_byte(NULL, len, 42, &n) == 1 && n == 0);
    assert(tep_count_byte(data, len, 42, NULL) == 1);
    assert(tep_count_byte(data, SIZE_MAX, 42, &n) == 2 && n == 0);
    for (int i = 0; i < 3; ++i)
        assert(tep_count_byte(data, len, 42, &n) == 0 && n == expected);
    const size_t rounds = sizeof data / len;
    size_t total = 0;
    unsigned errors = 0;
    allocations = 0;
    const uint64_t start = now_ns();
    for (size_t i = 0; i < rounds; ++i) {
        errors |= tep_count_byte(data, len, 42, &n);
        total += n;
    }
    const uint64_t elapsed = now_ns() - start;
    unsigned long calls = allocations;
    assert(!errors && total == rounds * expected);
    printf("%llu %zu %zu %lu %ld\n", (unsigned long long)elapsed, total, rounds, calls, peak_kib());
    return 0;
}
