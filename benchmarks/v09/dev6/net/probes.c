// Linux microbenchmarks. Measure actual socket I/O in the same thread without
// process startup, DNS, or external peers. Check the returned payload each time.
#include "runtime/host.c"
#include <assert.h>

static uint64_t ns(void) {
    struct timespec t;
    assert(!clock_gettime(CLOCK_MONOTONIC, &t));
    return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static size_t probe_header(int *fds, size_t bytes, unsigned char *source) {
    assert(send(fds[0], source, bytes + 1, 0) == (ssize_t)bytes + 1);
    TepBuffer head;
    assert(!tep_rt_headers_timeout(fds[1], bytes, 1000, &head));
    assert(head.len == bytes && !memcmp(head.data, source, bytes));
    tep_rt_free(head.data);
    unsigned char ch;
    assert(recv(fds[1], &ch, 1, 0) == 1 && ch == 'b');
    return head.len + ch;
}

static size_t probe_udp(int *fds, uint64_t port, unsigned char value) {
    unsigned char ch;
    const unsigned char *ip = (const unsigned char *)"127.0.0.1";
    assert(!tep_rt_send_to(fds[0], &value, 1, ip, 9, port));
    assert(recv(fds[1], &ch, 1, 0) == 1 && ch == value);
    return ch;
}

static void poll_write(TepAsyncFuture future) {
    int32_t result[2] = {1, 0};
    assert(tep_async_io_tcp_write_poll(future.state, NULL, result));
    assert(!result[0]);
    tep_async_io_tcp_write_drop(future.state);
}

// Compare the same two spans, fully consumed, from a ready socket pair.
static size_t probe_write(int *fds, int async, unsigned char value) {
    unsigned char header[96] = {0}, body[32], actual[128];
    memset(body, value, sizeof body);
    if (async) {
        TepAsyncFuture first;
#ifdef PAIR
        tep_rt_async_tcp_write_pair_new(fds[0], header, sizeof header, body, sizeof body, 4, &first);
        poll_write(first);
#else
        tep_rt_async_tcp_write_all_new(fds[0], header, sizeof header, 4, &first);
        poll_write(first);
        TepAsyncFuture second;
        tep_rt_async_tcp_write_all_new(fds[0], body, sizeof body, 4, &second);
        poll_write(second);
#endif
    } else {
#ifdef PAIR
        size_t n;
        assert(!tep_rt_send_pair(fds[0], header, sizeof header, body, sizeof body, &n));
        assert(n == sizeof actual);
#else
        assert(!tep_rt_send(fds[0], header, sizeof header));
        assert(!tep_rt_send(fds[0], body, sizeof body));
#endif
    }
    assert(recv(fds[1], actual, sizeof actual, MSG_WAITALL) == sizeof actual);
    assert(!memcmp(actual, header, sizeof header));
    assert(!memcmp(actual + sizeof header, body, sizeof body));
    return actual[sizeof actual - 1];
}

int main(int argc, char **argv) {
    assert(argc == 3);
    int fds[2];
    size_t bytes = strtoul(argv[1], NULL, 10);
    size_t rounds = strtoul(argv[2], NULL, 10);
    uint64_t port = 0;
    unsigned char *source = malloc(bytes + 1);
    if (bytes == 1 || bytes == 2) {
        assert(!socketpair(AF_UNIX, SOCK_STREAM, 0, fds));
    } else if (bytes) {
        assert(bytes >= 4 && bytes < 65536);
        assert(!socketpair(AF_UNIX, SOCK_STREAM, 0, fds));
        memset(source, 'a', bytes);
        memcpy(source + bytes - 4, "\r\n\r\nb", 5);
    } else {
        const unsigned char *ip = (const unsigned char *)"127.0.0.1";
        uint64_t fd;
        for (int i = 0; i < 2; i++) {
            assert(!tep_rt_udp(ip, 9, 0, &fd));
            fds[i] = fd;
        }
        assert(!tep_rt_port(fd, &port));
    }
    size_t sum = 0;
    uint64_t start = 0;
    for (size_t i = 0; i < rounds + 256; ++i) {
        if (i == 256) start = ns();
        if (bytes == 1 || bytes == 2) sum += probe_write(fds, bytes == 2, (unsigned char)i);
        else sum += bytes ? probe_header(fds, bytes, source) : probe_udp(fds, port, (unsigned char)i);
    }
    printf("%zu %llu\n", sum, (unsigned long long)(ns() - start));
    close(fds[0]);
    close(fds[1]);
    free(source);
}
