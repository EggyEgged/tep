// Compile against the real runtime to cover boundary scans and body ownership.
#include "../../runtime/host.c"
#include <assert.h>

static void check_splits(unsigned char *source, size_t len) {
    for (size_t split = 0; split <= len; ++split) {
        TepBuffer head = {.data = source, .len = split, .cap = split};
        size_t expected = 0;
        for (size_t end = split + 1; end <= len; ++end)
            if (end >= 4 && !memcmp(source + end - 4, "\r\n\r\n", 4)) {
                expected = end - split;
                break;
            }
        size_t found = net_header_end(&head, source + split, len - split);
        assert(found == expected);
    }
}

#ifdef INJECT_FAILURE
static size_t fail_size;
void *__real_malloc(size_t);
void *__wrap_malloc(size_t n) {
    if (n == fail_size && n) {
        fail_size = 0;
        return NULL;
    }
    return __real_malloc(n);
}
#endif

static void test_writes(void) {
    unsigned char a[] = {0x00, 0x01, 0xff, 0x03};
    unsigned char b[] = {0x04, 0x05, 0x00, 0xfd};
    unsigned char got[8];
    size_t written;
    int pair[2];
    assert(!socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
    assert(!tep_rt_send_pair(pair[0], a, 0, b, 0, &written) && !written);
    assert(!tep_rt_send_pair(pair[0], a, 4, b, 4, &written) && written == 8);
    assert(recv(pair[1], got, 8, MSG_WAITALL) == 8);
    assert(!memcmp(a, got, 4) && !memcmp(b, got + 4, 4));

    // Reject impossible sizes without touching either source. An allocation
    // error on the larger payload must still be reportable to the poller.
    TepAsyncFuture fut;
    struct { int32_t tag, error; } result = {0};
    tep_rt_async_tcp_write_pair_new(pair[0], a, SIZE_MAX, b, 4, 4, &fut);
    assert(tep_async_io_tcp_write_poll(fut.state, NULL, &result));
    assert(result.tag == 1 && result.error == ENOMEM);
    tep_async_io_tcp_write_drop(fut.state);
#ifdef INJECT_FAILURE
    fail_size = sizeof(TepAsyncIoTcpWriteState) + 8;
    tep_rt_async_tcp_write_pair_new(pair[0], a, 4, b, 4, 4, &fut);
    assert(!fail_size);
    assert(tep_async_io_tcp_write_poll(fut.state, NULL, &result));
    assert(result.tag == 1 && result.error == ENOMEM);
    tep_async_io_tcp_write_drop(fut.state);
#endif
    tep_rt_async_tcp_write_pair_new(pair[0], a, 4, b, 4, 4, &fut);
    tep_async_io_tcp_write_drop(fut.state); // cancel before poll
    tep_rt_async_tcp_write_pair_new(pair[0], a, 4, b, 4, 4, &fut);
    memset(a, 0, sizeof a);
    memset(b, 0, sizeof b);
    close(pair[0]);
    assert(tep_async_io_tcp_write_poll(fut.state, NULL, &result));
    assert(!result.tag);
    tep_async_io_tcp_write_drop(fut.state);
    unsigned char actual[8];
    assert(recv(pair[1], actual, 8, MSG_WAITALL) == 8);
    assert(!memcmp(actual, got, 8));
    assert(recv(pair[1], actual, 1, 0) == 0);
    close(pair[1]);

    assert(!socketpair(AF_UNIX, SOCK_STREAM | SOCK_NONBLOCK, 0, pair));
    int bufsize = 4096;
    assert(!setsockopt(pair[0], SOL_SOCKET, SO_SNDBUF, &bufsize, sizeof bufsize));
    unsigned char large[65536] = {0};
    assert(!tep_rt_send_pair(pair[0], a, 4, large, sizeof large, &written));
    assert(written > 4 && written < sizeof large + 4);
    close(pair[1]);
    assert(tep_rt_send_pair(pair[0], a, 4, b, 4, &written) == EPIPE);
    close(pair[0]);
}

static void test_addresses(void) {
    NetAddresses resolved;
    const char *literals[] = {"127.0.0.1", "::1", "::ffff:127.0.0.1", "127.1", "localhost"};
    for (size_t i = 0; i < sizeof literals / sizeof *literals; i++) {
        const char *ip = literals[i];
        assert(!resolve_host((const unsigned char *)ip, strlen(ip), 65535, SOCK_DGRAM, &resolved));
        struct addrinfo hints = {.ai_family=AF_UNSPEC, .ai_socktype=SOCK_DGRAM, .ai_flags=AI_NUMERICSERV};
        struct addrinfo *expected;
        assert(!getaddrinfo(ip, "65535", &hints, &expected));
        assert(resolved.first->ai_family == expected->ai_family);
        assert(resolved.first->ai_protocol == expected->ai_protocol);
        assert(resolved.first->ai_addrlen == expected->ai_addrlen);
        assert(!memcmp(resolved.first->ai_addr, expected->ai_addr, expected->ai_addrlen));
        freeaddrinfo(expected);
        net_addresses_free(&resolved);
    }
    assert(resolve_host((const unsigned char *)"127.0.0.1\0x",11,0,SOCK_DGRAM,&resolved) == EINVAL);
    assert(resolve_host((const unsigned char *)"::1",3,65536,SOCK_STREAM,&resolved) == EINVAL);
}

int main(void) {
    test_writes();
    test_addresses();
    unsigned char bytes[16384];
    for (unsigned i = 0; i < 4096; ++i) {
        for (unsigned j = 0; j < 6; ++j)
            bytes[j] = (const unsigned char[]){'\r', '\n', '\0', 'x'}[(i >> (2*j)) & 3];
        check_splits(bytes, 6);
    }
    srand(6106);
    for (unsigned i = 0; i < 500; ++i) {
        size_t len = rand() % 160;
        for (size_t j = 0; j < len; ++j)
            bytes[j] = (const unsigned char[]){'\r', '\n', 'a', 0xff, 'x'}[rand() % 5];
        check_splits(bytes, len);
    }
    int pair[2];
    assert(!socketpair(AF_UNIX, SOCK_STREAM, 0, pair));
    TepBuffer head;
    assert(tep_rt_headers_timeout(pair[0], 4, 1, &head) == ETIMEDOUT);
    assert(!head.len && head.data == &empty_storage);
    for (size_t len = 4088; len < 8200; ++len) {
        memset(bytes, 'x', len);
        memcpy(bytes + len - 4, "\r\n\r\nbody", 8);
        assert(!tep_rt_send(pair[1], bytes, len + 4));
        assert(!tep_rt_headers_timeout(pair[0], len, 1000, &head));
        assert(head.len == len && !memcmp(head.data, bytes, len));
        tep_rt_free(head.data);
        assert(recv(pair[0], bytes, 4, MSG_WAITALL) == 4 && !memcmp(bytes,"body",4));
    }
    assert(!tep_rt_send(pair[1], (const unsigned char *)"xxxx\r\n\r\n", 8));
    assert(tep_rt_headers(pair[0], 7, &head) == EMSGSIZE);
    assert(recv(pair[0], bytes, 1, 0) == 1 && bytes[0] == '\n');
    assert(!tep_rt_send(pair[1], (const unsigned char *)"\xff\r\n\r\n", 5));
    assert(tep_rt_headers(pair[0], 5, &head) == EILSEQ);
    assert(!head.len && head.data == &empty_storage);
    close(pair[1]);
    assert(tep_rt_headers_timeout(pair[0], 4, 1000, &head) == ECONNRESET);
    close(pair[0]);
    puts("header boundaries OK");
}
