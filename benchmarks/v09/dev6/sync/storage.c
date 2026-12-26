// Linux/glibc diagnostic. Link the actual runtime as a separate object.
// Record allocator footprint across batches, including thread allocator caches.
#define _GNU_SOURCE
#include <assert.h>
#include <inttypes.h>
#include <malloc.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <time.h>
#include <unistd.h>

typedef void (*Drop)(void *);
void *tep_rt_pool_new(size_t);
void tep_rt_pool_drop(void *);
int tep_rt_pool_submit(void *, void (*)(void *, void *), const void *, size_t, size_t, Drop, size_t,
                       size_t, Drop, void **);
void tep_rt_pool_task_join(void *, void *);
void *tep_rt_semaphore_new(size_t);
void tep_rt_semaphore_acquire(void *);
void tep_rt_semaphore_release(void *, size_t);
void tep_rt_semaphore_drop(void *);
void tep_rt_semaphore_permit_drop(void *);
static uint64_t now(clockid_t mode) {
    struct timespec ts;
    assert(!clock_gettime(mode, &ts));
    return ts.tv_sec * UINT64_C(1000000000) + ts.tv_nsec;
}
static void square(void *in, void *out) {
    uint64_t value = *(uint64_t *)in;
    *(uint64_t *)out = value * value;
}

static size_t heap(void) {
    struct mallinfo2 m = mallinfo2();
    return m.uordblks + m.hblkhd;
}
int main(int argc, char **argv) {
    assert(argc == 3);
    int rounds = atoi(argv[1]), batch = atoi(argv[2]);
    void **handles = malloc(sizeof(*handles) * batch);
    assert(handles);
    uint64_t total = 0, expected = 0;
    struct rusage before, after;
    size_t base = heap();
    uint64_t begin = now(CLOCK_MONOTONIC);
    void *pool = tep_rt_pool_new(2);
    assert(pool);
    uint64_t create = now(CLOCK_MONOTONIC) - begin;
    size_t empty = heap(), peak = empty, first = 0, mid = 0;
    getrusage(RUSAGE_SELF, &before);
    begin = now(CLOCK_MONOTONIC);
    for (int r = 0; r < rounds; r++) {
        for (int i = 0; i < batch; i++) {
            uint64_t x = (uint64_t)r * batch + i;
            expected += x * x;
            assert(!tep_rt_pool_submit(pool, square, &x, 8, 8, NULL, 8, 8, NULL, &handles[i]));
        }
        if (!r || r == rounds / 2 || r == rounds - 1) {
            size_t live = heap();
            if (live > peak)
                peak = live;
        }
        for (int i = 0; i < batch; i++) {
            uint64_t y;
            tep_rt_pool_task_join(handles[i], &y);
            total += y;
        }
        if (r == 0)
            first = heap();
        if (r == rounds / 2)
            mid = heap();
    }
    uint64_t elapsed = now(CLOCK_MONOTONIC) - begin;
    getrusage(RUSAGE_SELF, &after);
    assert(total == expected);
    size_t end = heap();
    usleep(10000);
    begin = now(CLOCK_PROCESS_CPUTIME_ID);
    usleep(100000);
    uint64_t idle = now(CLOCK_PROCESS_CPUTIME_ID) - begin;
    begin = now(CLOCK_MONOTONIC);
    tep_rt_pool_drop(pool);
    uint64_t shutdown = now(CLOCK_MONOTONIC) - begin;
    size_t dropped = heap();
    free(handles);
    void *s = tep_rt_semaphore_new(1);
    begin = now(CLOCK_MONOTONIC);
    for (size_t i = 0; i < 500000; i++) {
        tep_rt_semaphore_acquire(s);
#ifdef DEV6
        tep_rt_semaphore_permit_drop(s);
#else
        tep_rt_semaphore_release(s, 1);
        tep_rt_semaphore_drop(s);
#endif
    }
    uint64_t sem = now(CLOCK_MONOTONIC) - begin;
    tep_rt_semaphore_drop(s);
    printf("%" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64
           " %zu %zu %zu %zu %zu %zu %zu %ld %ld\n",
           total, create, elapsed, idle, shutdown, sem, base, empty, peak, first, mid, end, dropped,
           after.ru_nvcsw - before.ru_nvcsw, after.ru_nivcsw - before.ru_nivcsw);
}
