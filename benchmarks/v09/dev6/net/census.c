// Untimed Linux executable only. Read each snapshot from the event loop,
// outside the signal handler and before the next blocking wait.
#define KERNEL census_unused
// Renaming the unused main removes C's implicit zero return for that
// function. Only its allocation observer is linked into this executable.
#define main dev4_heap_main
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wreturn-type"
#include "../../dev4/heap.c"
#pragma clang diagnostic pop
#undef main
#include <errno.h>
#include <signal.h>
#include <sys/epoll.h>
#include <sys/socket.h>
#include <unistd.h>

uint64_t census_unused(uint64_t id, uint64_t n, uint64_t seed) {
    (void)id; (void)n; (void)seed;
    abort();
}

static volatile sig_atomic_t report;
static _Atomic size_t sends, receives, closes, controls, waits;

static void mark(int sig) { (void)sig; report = 1; }

__attribute__((constructor)) static void install(void) {
    struct sigaction sa = {.sa_handler=mark};
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGUSR1, &sa, NULL)) abort();
}

static void snapshot(void) {
    report = 0;
    pthread_mutex_lock(&lock);
    size_t row[] = {calls, requested, peak, live, peak_usable, used, unknown,
                    atomic_load(&copied), sends, receives, closes, controls, waits};
    peak = live;
    peak_usable = usable;
    pthread_mutex_unlock(&lock);
    if (write(STDERR_FILENO, row, sizeof row) != sizeof row) abort();
}

int __real_epoll_wait(int, struct epoll_event *, int, int);
int __wrap_epoll_wait(int fd, struct epoll_event *events, int n, int timeout) {
    if (report) snapshot();
    ++waits;
    int rc = __real_epoll_wait(fd, events, n, timeout);
    int save = errno;
    if (report) snapshot();
    errno = save;
    return rc;
}

int __real_epoll_ctl(int, int, int, struct epoll_event *);
int __wrap_epoll_ctl(int ep, int op, int fd, struct epoll_event *event) {
    ++controls;
    return __real_epoll_ctl(ep, op, fd, event);
}
int __real_close(int);
int __wrap_close(int fd) { ++closes; return __real_close(fd); }

ssize_t __real_recv(int, void *, size_t, int);
ssize_t __wrap_recv(int fd, void *buf, size_t n, int flags) {
    ++receives;
    return __real_recv(fd, buf, n, flags);
}
ssize_t __real_recvfrom(int, void *, size_t, int, struct sockaddr *, socklen_t *);
ssize_t __wrap_recvfrom(int fd, void *buf, size_t n, int flags, struct sockaddr *a, socklen_t *len) {
    ++receives;
    return __real_recvfrom(fd, buf, n, flags, a, len);
}
ssize_t __real_recvmsg(int, struct msghdr *, int);
ssize_t __wrap_recvmsg(int fd, struct msghdr *msg, int flags) {
    ++receives;
    return __real_recvmsg(fd, msg, flags);
}
ssize_t __real_send(int, const void *, size_t, int);
ssize_t __wrap_send(int fd, const void *buf, size_t n, int flags) {
    ++sends;
    return __real_send(fd, buf, n, flags);
}
ssize_t __real_sendto(int, const void *, size_t, int, const struct sockaddr *, socklen_t);
ssize_t __wrap_sendto(int fd, const void *buf, size_t n, int flags,
                      const struct sockaddr *a, socklen_t len) {
    ++sends;
    return __real_sendto(fd, buf, n, flags, a, len);
}
