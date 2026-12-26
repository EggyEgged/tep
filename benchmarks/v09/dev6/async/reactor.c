// Linux. Timings for a ready batch are separate from creating the 2N sockets.
#include "host.c"
#include <assert.h>

static uint64_t now_ns(void) {
    struct timespec t;
    assert(clock_gettime(CLOCK_MONOTONIC, &t) == 0);
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

int main(int argc, char **argv) {
    assert(argc == 3);
    size_t n = strtoull(argv[1], NULL, 10), rounds = strtoull(argv[2], NULL, 10);
    assert(n && n <= 4096 && rounds);
    TepAsyncRuntime *rt = tep_rt_async_rt_current_thread();
    tep_async_set_current_rt(rt);
    int (*sockets)[2] = calloc(n, sizeof(*sockets));
    uint64_t *keys = calloc(n, sizeof(*keys));
    assert(keys && sockets);
    for (size_t i = 0; i < n; i++) {
        assert(socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, sockets[i]) == 0);
        int fd = sockets[i][0];
        assert(tep_rt_async_reactor_register_fd(NULL, fd, EPOLLIN) == 0);
        keys[i] = tep_async_fd_find_locked(rt, fd)->token;
        assert(keys[i] && tep_async_fd_find_by_token_locked(rt, keys[i])->fd == fd);
    }
    uint64_t lookup = 0, dispatch = 0, transport = 0, checksum = 0;
    for (size_t round = 0; round <= rounds; round++) {
        uint64_t start = now_ns();
        for (size_t i = 0; i < n; i++) {
            size_t k = (i * 937 + round) % n;
            TepAsyncFdEntry *e = tep_async_fd_find_by_token_locked(rt, keys[k]);
            assert(e && e->fd == sockets[k][0]);
            checksum += (unsigned)e->fd;
        }
        uint64_t a = now_ns();
        for (size_t i = 0; i < n; i++) assert(write(sockets[i][1], "z", 1) == 1);
        uint64_t b = now_ns();
        for (size_t i = 0; i < n; i += TEP_ASYNC_EPOLL_BATCH) tep_async_poll_reactor(rt, 0);
        uint64_t c = now_ns();
        for (size_t i = 0; i < n; i++) {
            uint64_t events = 0;
            int fd = sockets[i][0];
            assert(tep_rt_async_reactor_wait_fd(NULL, fd, EPOLLIN, &events) == 1);
            assert(events & EPOLLIN);
            char byte;
            assert(read(fd, &byte, 1) == 1 && byte == 'z');
        }
        uint64_t d = now_ns();
        if (round) {
            lookup += a - start;
            dispatch += c - b;
            transport += d - a;
        }
    }
    for (size_t i = 0; i < n; i++) {
        int fd = sockets[i][0];
        assert(!tep_rt_async_reactor_deregister_fd(fd));
        assert(!tep_rt_async_reactor_register_fd(NULL, fd, EPOLLIN));
        assert(!tep_async_fd_find_by_token_locked(rt, keys[i]));
        assert(!tep_rt_async_reactor_deregister_fd(fd));
        close(fd);
        close(sockets[i][1]);
    }
    assert(!rt->fd_count);
    tep_async_set_current_rt(NULL);
    tep_rt_async_rt_drop(rt);
    free(sockets);
    free(keys);
    printf("%llu %llu %llu %llu\n", (unsigned long long)lookup, (unsigned long long)dispatch,
           (unsigned long long)transport, (unsigned long long)checksum);
}
