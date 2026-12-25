#define _POSIX_C_SOURCE 200809L
#include <arpa/inet.h>
#include <netinet/in.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

static uint64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return (uint64_t)ts.tv_sec * UINT64_C(1000000000) + (uint64_t)ts.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    unsigned long port = strtoul(argv[1], NULL, 10);
    unsigned long count = strtoul(argv[2], NULL, 10);

    static const char req[] =
        "GET /ping HTTP/1.1\r\n"
        "Host: 127.0.0.1\r\n"
        "Connection: close\r\n\r\n";

    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)port);
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);

    char buf[1024];
    uint64_t start = now_ns();
    for (unsigned long i = 0; i < count; ++i) {
        int fd = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
        if (fd < 0) return 2;
        if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) return 3;
        size_t sent = 0, req_len = sizeof(req) - 1;
        while (sent < req_len) {
            ssize_t n = send(fd, req + sent, req_len - sent, MSG_NOSIGNAL);
            if (n <= 0) return 4;
            sent += (size_t)n;
        }
        size_t got = 0;
        while (got < sizeof(buf) - 1) {
            ssize_t n = recv(fd, buf + got, sizeof(buf) - 1 - got, 0);
            if (n < 0) return 5;
            if (n == 0) break;
            got += (size_t)n;
        }
        close(fd);
        buf[got] = '\0';
        if (strncmp(buf, "HTTP/1.1 200 ", 13) != 0) return 6;
        char *body = strstr(buf, "\r\n\r\n");
        if (!body || strcmp(body + 4, "pong") != 0) return 7;
    }
    uint64_t elapsed = now_ns() - start;
    printf("%zu\n", (size_t)elapsed);
    return 0;
}
