// Untimed Linux probes. Perf events inherit onto every worker. An independent
// build wraps pthread entry points to count queue and parking operations.
#define _GNU_SOURCE
#include <assert.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>

int __real_main(int, char **);
#ifdef LOCKS
enum { LOCK, SIGNAL, BROADCAST, WAIT, BARRIER, MAX };
typedef struct {
    _Alignas(128) size_t counts[MAX];
} Lane;
static Lane lanes[128];
static _Thread_local Lane *local;
static _Atomic size_t used;
static void count(unsigned index) {
    if (!local) {
        size_t i = atomic_fetch_add(&used, 1);
        assert(i < sizeof(lanes) / sizeof(*lanes));
        local = &lanes[i];
    }
    local->counts[index]++;
}
#define ONE(name, type, index)                        \
    int __real_##name(type *);                        \
    int __wrap_##name(type *p) {                      \
        count(index);                                 \
        return __real_##name(p);                      \
    }
ONE(pthread_mutex_lock, pthread_mutex_t, LOCK)
ONE(pthread_cond_signal, pthread_cond_t, SIGNAL)
ONE(pthread_cond_broadcast, pthread_cond_t, BROADCAST)
ONE(pthread_barrier_wait, pthread_barrier_t, BARRIER)
int __real_pthread_cond_wait(pthread_cond_t *, pthread_mutex_t *);
int __wrap_pthread_cond_wait(pthread_cond_t *c, pthread_mutex_t *m) {
    count(WAIT);
    return __real_pthread_cond_wait(c, m);
}

int __wrap_main(int argc, char **argv) {
    int rc = __real_main(argc, argv);
    for (int i = 0; i < MAX; i++) {
        size_t total = 0;
        for (size_t j = 0; j < used; ++j)
            total += lanes[j].counts[i];
        printf("%zu ", total);
    }
    puts("");
    return rc;
}
#else
#include <errno.h>
#include <linux/perf_event.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <unistd.h>

int __wrap_main(int argc, char **argv) {
    unsigned events[] = {PERF_COUNT_HW_CPU_CYCLES, PERF_COUNT_HW_INSTRUCTIONS,
                         PERF_COUNT_HW_BRANCH_MISSES, PERF_COUNT_HW_CACHE_MISSES};
    int fds[4];
    for (unsigned i = 0; i < 4; i++) {
        struct perf_event_attr attr = {
            .type = PERF_TYPE_HARDWARE, .size = sizeof(attr), .config = events[i],
            .disabled = 1, .exclude_kernel = 1, .exclude_hv = 1, .inherit = 1,
            .read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING,
        };
        int fd = syscall(SYS_perf_event_open, &attr, 0, -1, -1, 0);
        fds[i] = fd < 0 ? -errno : fd;
    }
    for (int i = 0; i < 4; ++i)
        if (fds[i] >= 0) assert(ioctl(fds[i], PERF_EVENT_IOC_ENABLE, 0) == 0);
    int rc = __real_main(argc, argv);
    for (int i = 0; i < 4; ++i)
        if (fds[i] >= 0) assert(ioctl(fds[i], PERF_EVENT_IOC_DISABLE, 0) == 0);
    for (int i = 0; i < 4; i++) {
        int fd = fds[i];
        uint64_t buf[3];
        if (fd < 0) printf("%d ", fd);
        else {
            int complete = read(fd, buf, sizeof(buf)) == sizeof(buf) && buf[1] && buf[1] == buf[2];
            printf("%" PRIu64 " ", complete ? buf[0] : 0);
            close(fd);
        }
    }
    puts("");
    return rc;
}
#endif
