#define _POSIX_C_SOURCE 200809L
#include <arpa/inet.h>
#include <netinet/in.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static int write_all(int fd, const char *buf, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = send(fd, buf + sent, len - sent, MSG_NOSIGNAL);
        if (n <= 0) return -1;
        sent += (size_t)n;
    }
    return 0;
}

int main(int argc, char **argv) {
    unsigned long max_requests = argc > 1 ? strtoul(argv[1], NULL, 10) : 200;
    int srv = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (srv < 0) return 1;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_port = 0;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (bind(srv, (struct sockaddr *)&addr, sizeof(addr)) != 0) return 1;
    if (listen(srv, 16) != 0) return 1;
    socklen_t alen = sizeof(addr);
    if (getsockname(srv, (struct sockaddr *)&addr, &alen) != 0) return 1;
    printf("http://127.0.0.1:%u/\n", (unsigned)ntohs(addr.sin_port));
    fflush(stdout);

    static const char ok_resp[] =
        "HTTP/1.1 200 OK\r\n"
        "Content-Type: text/plain; charset=utf-8\r\n"
        "Content-Length: 4\r\n"
        "Connection: close\r\n\r\n"
        "pong";
    static const char not_found[] =
        "HTTP/1.1 404 Not Found\r\n"
        "Content-Type: text/plain; charset=utf-8\r\n"
        "Content-Length: 7\r\n"
        "Connection: close\r\n\r\n"
        "missing";
    static const char bad_req[] =
        "HTTP/1.1 400 Bad Request\r\n"
        "Content-Type: text/plain; charset=utf-8\r\n"
        "Content-Length: 3\r\n"
        "Connection: close\r\n\r\n"
        "bad";

    char buf[4096];
    for (unsigned long i = 0; i < max_requests; ++i) {
        int fd = accept(srv, NULL, NULL);
        if (fd < 0) return 1;
        size_t used = 0;
        int done = 0;
        while (used < sizeof(buf) - 1) {
            ssize_t n = recv(fd, buf + used, sizeof(buf) - 1 - used, 0);
            if (n <= 0) break;
            used += (size_t)n;
            buf[used] = '\0';
            if (strstr(buf, "\r\n\r\n") != NULL) {
                done = 1;
                break;
            }
        }
        if (!done) {
            (void)write_all(fd, bad_req, sizeof(bad_req) - 1);
        } else if (strncmp(buf, "GET /ping HTTP/1.1\r\n", 20) == 0) {
            if (write_all(fd, ok_resp, sizeof(ok_resp) - 1) != 0) {
                close(fd);
                close(srv);
                return 1;
            }
        } else {
            (void)write_all(fd, not_found, sizeof(not_found) - 1);
        }
        close(fd);
    }
    close(srv);
    return 0;
}
