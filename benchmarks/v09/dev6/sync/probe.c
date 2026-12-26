// Shared observer and exact kernel. The callback is compiled once and linked
// into all controls so this study compares dispatch and data movement.
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>
uint64_t transfer(size_t, size_t, size_t, size_t, size_t, uint64_t, size_t);
void dispatch(size_t, size_t, size_t, void *, void (*)(void *, size_t), uint64_t *);
uint64_t now_ns(void) {
    struct timespec ts;
    assert(!clock_gettime(CLOCK_MONOTONIC, &ts));
    return ts.tv_sec * UINT64_C(1000000000) + ts.tv_nsec;
}
typedef struct {
    uint64_t *x;
    size_t len, grain, rounds;
} Context;
static __attribute__((noinline)) void transform(void *ctx, size_t slot) {
    Context *c = ctx;
    size_t start = c->grain * slot, end = start + c->grain;
    if (end > c->len)
        end = c->len;
    for (size_t i = start; i < end; i++) {
        uint64_t x = c->x[i] + 7;
        for (size_t j = 0; j < c->rounds; j++) {
            x ^= x >> 11;
            x *= UINT64_C(0xd6e8feb86659fd93);
        }
        c->x[i] = x;
    }
}
static uint64_t cpu(struct rusage *r) {
    return (r->ru_utime.tv_sec + r->ru_stime.tv_sec) * UINT64_C(1000000) + r->ru_utime.tv_usec +
           r->ru_stime.tv_usec;
}
// ru_maxrss may inherit the Python launcher's high water mark on Linux.
static long rss(void) {
    char line[128];
    long peak = -1;
    FILE *f = fopen("/proc/self/status", "r");
    if (!f)
        return -1;
    while (fgets(line, sizeof(line), f))
        if (sscanf(line, "VmHWM: %ld", &peak) == 1)
            break;
    fclose(f);
    return peak;
}
int main(int argc, char **argv) {
    assert(argc == 9);
    size_t n = atol(argv[2]), p = atol(argv[3]), a = atol(argv[4]), b = atol(argv[5]),
           c = atol(argv[6]), d = atol(argv[7]), seed = atol(argv[8]);
    struct rusage before, after;
    uint64_t start, stop, marks[2] = {0}, total = 0;
    Context state = {0};
    if (!strcmp(argv[1], "channel")) {
        getrusage(RUSAGE_SELF, &before);
        start = now_ns();
        total = transfer(n, b, p, a, c, seed, d);
        marks[0] = start;
        marks[1] = stop = now_ns();
        getrusage(RUSAGE_SELF, &after);
        assert(total == n * seed + n * (n - 1) / 2);
    } else {
        state = (Context){malloc(n * sizeof(uint64_t)), n, a, b};
        assert(state.x);
        for (size_t i = 0; i < n; ++i)
            state.x[i] = seed + i;
        size_t jobs = 1 + (n - 1) / a;
        getrusage(RUSAGE_SELF, &before);
        start = now_ns();
        dispatch(p, jobs, c, &state, transform, marks);
        stop = now_ns();
        getrusage(RUSAGE_SELF, &after);
        for (size_t i = 0; i < n; i++)
            total += (i + 1) * state.x[i];
        free(state.x);
    }
    printf("%" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %ld %ld %ld\n", total,
           marks[0] - start, marks[1] - marks[0], stop - marks[1], cpu(&after) - cpu(&before),
           after.ru_nvcsw - before.ru_nvcsw, after.ru_nivcsw - before.ru_nivcsw, rss());
}
