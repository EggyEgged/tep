// One uninstrumented, externally compiled kernel per executable. The optimizer
// cannot hoist an invariant call across the timing loop or see through observe.
#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <linux/perf_event.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

extern uint64_t KERNEL(uint64_t, uint64_t, uint64_t);
void observe(const uint8_t *data, size_t n) {
    __asm__ volatile("" : : "r"(data), "r"(n) : "memory");
}

#ifdef ALLOCATIONS
#include <stdatomic.h>
static _Atomic uint64_t allocations, bytes;
static void record(size_t size) {
    atomic_fetch_add_explicit(&allocations, 1, memory_order_relaxed);
    atomic_fetch_add_explicit(&bytes, size, memory_order_relaxed);
}
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
void *__real_realloc(void *, size_t);
int __real_posix_memalign(void **, size_t, size_t);
void *__wrap_malloc(size_t n) {
    record(n);
    return __real_malloc(n);
}
void *__wrap_calloc(size_t n, size_t size) {
    record(n * size);
    return __real_calloc(n, size);
}
void *__wrap_realloc(void *ptr, size_t n) {
    record(n);
    return __real_realloc(ptr, n);
}
int __wrap_posix_memalign(void **p, size_t align, size_t n) {
    record(n);
    return __real_posix_memalign(p, align, n);
}
#else
static uint64_t now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * UINT64_C(1000000000) + ts.tv_nsec;
}

// Group events so cycles/instructions describe the same interval. Discard
// unscheduled or multiplexed groups instead of extrapolating short samples.
static int counters(void) {
    unsigned events[] = {PERF_COUNT_HW_CPU_CYCLES, PERF_COUNT_HW_INSTRUCTIONS,
                         PERF_COUNT_HW_BRANCH_MISSES, PERF_COUNT_HW_CACHE_MISSES};
    int leader = -1;
    for (unsigned i = 0; i < 4; i++) {
        struct perf_event_attr attr = {
            .type = PERF_TYPE_HARDWARE, .size = sizeof(attr), .config = events[i],
            .disabled = i == 0, .exclude_kernel = 1, .exclude_hv = 1,
            .read_format = PERF_FORMAT_GROUP | PERF_FORMAT_TOTAL_TIME_ENABLED |
                           PERF_FORMAT_TOTAL_TIME_RUNNING,
        };
        int fd = syscall(SYS_perf_event_open, &attr, 0, -1, leader, 0);
        if (fd < 0) return -errno;
        if (!i) leader = fd;
    }
    return leader;
}
#endif

int main(int argc, char **argv) {
    if (argc != 6) return 2;
    uint64_t id = strtoull(argv[1], NULL, 10), n = strtoull(argv[2], NULL, 10);
    uint64_t seed = strtoull(argv[3], NULL, 10), want = strtoull(argv[4], NULL, 10);
    uint64_t reps = strtoull(argv[5], NULL, 10);
    if (!reps) return 2;
#ifdef ALLOCATIONS
    allocations = bytes = 0;
    uint64_t got = KERNEL(id, n, seed);
    printf("%" PRIu64 " %" PRIu64 "\n", (uint64_t)allocations, (uint64_t)bytes);
#else
    int leader = counters();
    uint64_t start = now();
    uint64_t got = KERNEL(id, n, seed);
    uint64_t first = now() - start;
    if (got != want) goto mismatch;
    if (KERNEL(id, n, seed) != want) return 3;
    if (leader >= 0) ioctl(leader, PERF_EVENT_IOC_ENABLE, PERF_IOC_FLAG_GROUP);
    start = now();
    uint64_t sum = 0;
    for (uint64_t i = 0; i < reps; ++i)
        sum += KERNEL(id, n, seed);
    uint64_t ns = now() - start;
    if (leader >= 0) ioctl(leader, PERF_EVENT_IOC_DISABLE, PERF_IOC_FLAG_GROUP);
    if (sum != want * reps) {
        fprintf(stderr, "batch checksum mismatch\n");
        return 3;
    }
    printf("%" PRIu64 " %" PRIu64, ns, first);
    uint64_t counts[7];
    if (leader >= 0 && read(leader, counts, sizeof counts) == sizeof counts &&
        counts[0] == 4 && counts[1] && counts[1] == counts[2]) {
        for (int i = 3; i < 7; i++) printf(" %" PRIu64, counts[i]);
    } else {
        printf(" %d", leader < 0 ? leader : 0);
    }
    putchar('\n');
mismatch:
#endif
    if (got != want) {
        fprintf(stderr, "id=%" PRIu64 " n=%" PRIu64 " seed=%" PRIu64
                        " expected=%" PRIu64 " got=%" PRIu64 "\n", id,n,seed,want,got);
        return 3;
    }
    return 0;
}
