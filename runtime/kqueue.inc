// Adapt Darwin kqueue to the runtime's edge-triggered readiness masks.
// The kernel echoes only an opaque 64-bit generation token. A stale event
// cannot dereference a freed registration. Token zero denotes a wakeup.
#include <sys/event.h>

enum { EPOLLIN = 1, EPOLLPRI = 2, EPOLLOUT = 4, EPOLLERR = 8, EPOLLHUP = 16,
       EPOLLRDHUP = 8192, EPOLLET = 1u << 31 };
typedef struct {
    uint32_t events;
    struct { uint64_t u64; } data;
} TepReadyEvent;

static int tep_kqueue_open(void) {
    int q = kqueue();
    if (q < 0) return -1;
    struct kevent e;
    EV_SET(&e, 1, EVFILT_USER, EV_ADD | EV_CLEAR, 0, 0, NULL);
    if (fcntl(q, F_SETFD, FD_CLOEXEC) == 0 && kevent(q, &e, 1, NULL, 0, NULL) == 0)
        return q;
    int error = errno;
    close(q);
    errno = error;
    return -1;
}

static void tep_kqueue_signal(int q) {
    struct kevent e;
    EV_SET(&e, 1, EVFILT_USER, 0, NOTE_TRIGGER, 0, NULL);
    while (kevent(q, &e, 1, NULL, 0, NULL) < 0 && errno == EINTR) {}
}

static int tep_kqueue_update(int q, int fd, uint32_t events, uint64_t token) {
    struct kevent e[2];
    int count = 0;
    if (events & (EPOLLIN | EPOLLPRI)) {
        EV_SET(&e[count], fd, EVFILT_READ, EV_ADD | EV_CLEAR, 0, 0, (void *)(uintptr_t)token);
        ++count;
    }
    if (events & EPOLLOUT) {
        EV_SET(&e[count], fd, EVFILT_WRITE, EV_ADD | EV_CLEAR, 0, 0, (void *)(uintptr_t)token);
        ++count;
    }
    return kevent(q, e, count, NULL, 0, NULL);
}

static void tep_reactor_delete(int q, int fd) {
    struct kevent e;
    EV_SET(&e, fd, EVFILT_READ, EV_DELETE, 0, 0, NULL);
    (void)kevent(q, &e, 1, NULL, 0, NULL);
    EV_SET(&e, fd, EVFILT_WRITE, EV_DELETE, 0, 0, NULL);
    (void)kevent(q, &e, 1, NULL, 0, NULL);
}

static int tep_reactor_wait(int q, TepReadyEvent *out, int capacity, int timeout_ms) {
    struct kevent events[64];
    struct timespec timeout = {timeout_ms / 1000, (timeout_ms % 1000) * 1000000L};
    int n = kevent(q, NULL, 0, events, capacity > 64 ? 64 : capacity,
                   timeout_ms < 0 ? NULL : &timeout);
    for (int i = 0; i < n; ++i) {
        out[i].data.u64 = (uintptr_t)events[i].udata;
        uint32_t flags = events[i].filter == EVFILT_WRITE ? EPOLLOUT : EPOLLIN;
        if (events[i].flags & EV_EOF) flags |= EPOLLHUP | EPOLLRDHUP;
        if (events[i].flags & EV_ERROR) flags |= EPOLLERR;
        out[i].events = flags;
    }
    return n;
}
