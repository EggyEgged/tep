// Linux loopback client. A request owns one lane until its entire response
// has been checked. In open loop the original schedule never slides.
#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum { LANES = 8, ASSET = 16384, MAX_REPLY = ASSET + 512 };
typedef struct {
    unsigned char request[512];
    size_t request_len, got;
    uint64_t start;
} Lane;
static Lane lanes[LANES];
static struct pollfd sockets[LANES];
static unsigned char expected[MAX_REPLY];
static size_t response_len;
static int echo, udp;

static uint64_t now(clockid_t clock) {
    struct timespec ts;
    assert(!clock_gettime(clock, &ts));
    return ts.tv_sec * 1000000000ull + ts.tv_nsec;
}

static void init(int port, const char *workload, const char *asset) {
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_port = htons(port),
                               .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    udp = !strcmp(workload, "udp");
    echo = udp || !strcmp(workload, "tcp");
    const int file = !strcmp(workload, "static");
    if (echo) {
        response_len = 64;
    } else {
        const char *kind = file ? "application/octet-stream" : "text/plain; charset=utf-8";
        response_len = snprintf((char *)expected, MAX_REPLY,
            "HTTP/1.1 200 OK\r\nContent-Type: %s\r\nConnection: keep-alive\r\nContent-Length: %d\r\n\r\n",
            kind, file ? ASSET : 6);
        if (file) {
            FILE *f = fopen(asset, "rb");
            assert(f && fread(expected + response_len, 1, ASSET, f) == ASSET && fgetc(f) == EOF);
            fclose(f);
            response_len += ASSET;
        } else {
            memcpy(expected + response_len, "hello\n", 6);
            response_len += 6;
        }
    }
    for (int i = 0; i < LANES; ++i) {
        int fd = socket(AF_INET, udp ? SOCK_DGRAM : SOCK_STREAM, 0);
        assert(fd >= 0);
        if (!udp) {
            int on = 1;
            assert(!setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &on, sizeof on));
        }
        assert(!connect(fd, (struct sockaddr *)&addr, sizeof addr));
        sockets[i] = (struct pollfd){.fd = fd, .events = POLLIN};
        Lane *lane = &lanes[i];
        if (echo) {
            lane->request_len = response_len;
            for (size_t j = 0; j < response_len; ++j)
                lane->request[j] = (unsigned char)(37 * j + i);
        } else {
            lane->request_len = snprintf((char *)lane->request, sizeof lane->request,
                "GET /%s HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\nX-Lane: %d\r\n\r\n",
                file ? "asset" : "", i);
        }
    }
}

static int cmp(const void *left, const void *right) {
    uint64_t a = *(const uint64_t *)left, b = *(const uint64_t *)right;
    return (a > b) - (a < b);
}

static double pct(const uint64_t *latencies, unsigned n, unsigned per_mille) {
    return n ? latencies[((uint64_t)n * per_mille + 999) / 1000 - 1] / 1000.0 : 0;
}

static void exercise(unsigned n, unsigned rate, unsigned burst, FILE *output) {
    uint64_t *latency = calloc(n, sizeof(uint64_t));
    assert(latency);
    unsigned sent = 0, done = 0, failed = 0, dropped = 0, expired = 0;
    unsigned active = 0, next = 0;
    const uint64_t timeout = 1000000000;
    if (output) {
        puts("READY");
        fflush(stdout);
        assert(getchar() == 'G');
    }
    const uint64_t cpu = now(CLOCK_PROCESS_CPUTIME_ID), start = now(CLOCK_MONOTONIC);
    const uint64_t period = rate ? 1000000000ull * burst / rate : 0;
    while (sent < n || active) {
        uint64_t current = now(CLOCK_MONOTONIC);
        while (sent < n) {
            uint64_t due = rate ? start + (sent / burst) * period : current;
            if (due > current) break;
            if (active == LANES) {
                if (!rate) break;
                ++sent; ++dropped;
                continue;
            }
            while (lanes[next].start) next = (next + 1) % LANES;
            Lane *lane = &lanes[next];
            lane->start = due;
            lane->got = 0;
            if (echo) memcpy(lane->request, &sent, sizeof sent);
            int fd = sockets[next].fd;
            ssize_t written = send(fd, lane->request, lane->request_len, MSG_NOSIGNAL | MSG_DONTWAIT);
            ++sent;
            next = (next + 1) % LANES;
            if (written != (ssize_t)lane->request_len) {
                ++failed;
                lane->start = 0;
                continue;
            }
            ++active;
            current = now(CLOCK_MONOTONIC);
        }
        if (sent == n && !active) break;
        uint64_t deadline = current + timeout;
        if (rate && sent < n) deadline = start + (sent / burst) * period;
        for (int i = 0; i < LANES; ++i)
            if (lanes[i].start && lanes[i].start + timeout < deadline)
                deadline = lanes[i].start + timeout;
        uint64_t wait = deadline > current ? deadline - current : 0;
        struct timespec ts = {(time_t)(wait / 1000000000), (long)(wait % 1000000000)};
        int ready = ppoll(sockets, LANES, &ts, NULL);
        if (ready < 0 && errno == EINTR) continue;
        assert(ready >= 0);
        current = now(CLOCK_MONOTONIC);
        for (int i = 0; i < LANES; ++i) {
            Lane *lane = &lanes[i];
            if (!lane->start) continue;
            if (current >= lane->start + timeout) {
                ++expired;
            } else if (!sockets[i].revents) {
                continue;
            } else {
                unsigned char buf[MAX_REPLY];
                ssize_t count = recv(sockets[i].fd, buf, sizeof buf, MSG_DONTWAIT);
                if (count < 0 && (errno == EAGAIN || errno == EINTR)) continue;
                const unsigned char *want = echo ? lane->request : expected;
                if (count <= 0 || (size_t)count > response_len - lane->got ||
                    (udp && (size_t)count != response_len) ||
                    memcmp(buf, want + lane->got, (size_t)count)) {
                    ++failed;
                } else {
                    lane->got += (size_t)count;
                    if (lane->got < response_len) continue;
                    latency[done++] = now(CLOCK_MONOTONIC) - lane->start;
                }
            }
            lane->start = 0;
            --active;
        }
    }
    uint64_t elapsed = now(CLOCK_MONOTONIC) - start;
    uint64_t client_ns = now(CLOCK_PROCESS_CPUTIME_ID) - cpu;
    assert(done + failed + expired + dropped == n);
    if (!output) {
        assert(done == n);
    } else {
        puts("DONE");
        fflush(stdout);
        assert(getchar() == 'G');
        assert(fwrite(latency, sizeof(*latency), done, output) == done);
        qsort(latency, done, sizeof(*latency), cmp);
        printf("{\"offered\":%u,\"completed\":%u,\"failed\":%u,\"dropped\":%u,\"timed_out\":%u,"
               "\"p50_us\":%.3f,\"p95_us\":%.3f,\"p99_us\":%.3f,\"p999_us\":%.3f,"
               "\"client_cpu_s\":%.9f,\"elapsed_s\":%.9f,\"rps\":%.3f,\"reply_bytes\":%zu}\n",
               n,done,failed,dropped,expired,pct(latency,done,500),pct(latency,done,950),
               pct(latency,done,990),pct(latency,done,999),client_ns/1e9,elapsed/1e9,
               done * 1e9 / elapsed,response_len);
    }
    free(latency);
}

int main(int argc, char **argv) {
    assert(argc == 8);
    init(atoi(argv[1]), argv[2], argv[3]);
    exercise(128, 0, 1, NULL);
    FILE *output = fopen(argv[7],"wb");
    assert(output);
    exercise(atoi(argv[4]), atoi(argv[5]), atoi(argv[6]), output);
    fclose(output);
    for (int i = 0; i < LANES; ++i) close(sockets[i].fd);
}
