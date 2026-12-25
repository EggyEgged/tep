// Two blocking HTTP workers for the loopback GET /health and POST /echo corpus.
// Each connection serves sequential requests until the client sends close.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int listener;
static _Atomic long remaining;

static void require(int success) {
    if (!success) {
        fputs("HTTP fixture failed\n", stderr);
        exit(1);
    }
}

static void serve(int fd) {
    const int one = 1;
    require(!setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof(one)));
    char bytes[65536 + 4096 + 1];
    char response[4096 + 256];
    for (;;) {
        char *end = NULL;
        size_t used = 0;
        while (!end) {
            ssize_t got = recv(fd, bytes + used, sizeof(bytes) - 1 - used, 0);
            require(got > 0);
            used += (size_t)got;
            bytes[used] = 0;
            end = strstr(bytes, "\r\n\r\n");
        }
        size_t head = (size_t)(end - bytes) + 4;
        require(head <= 65536);
        char *first = strstr(bytes, "\r\n");
        require(first != NULL && first <= end);
        *first = 0;
        size_t size = 0;
        int has_length = 0, close = 0, host = 0;
        unsigned count = 0;
        for (char *line = first + 2; line < end;) {
            char *next = strstr(line, "\r\n");
            require(next != NULL && next <= end && ++count <= 100);
            *next = 0;
            char *value = strchr(line, ':');
            require(value && value > line);
            *value++ = 0;
            value += strspn(value, " \t");
            if (!strcasecmp(line, "host"))
                host = (*value != 0);
            if (!strcasecmp(line, "connection"))
                close = !strcasecmp(value, "close");
            require(strcasecmp(line, "transfer-encoding") != 0);
            if (!strcasecmp(line, "content-length")) {
                require(!has_length && *value && value[strspn(value, "0123456789")] == 0);
                size = strtoul(value, NULL, 10);
                require(size <= 4096);
                has_length = 1;
            }
            line = next + 2;
        }
        require(host && used <= head + size);
        while (used < head + size) {
            ssize_t got = recv(fd, bytes + used, head + size - used, 0);
            require(got > 0);
            used += (size_t)got;
        }
        const char *payload, *mime = "application/json", *status = "200 OK";
        if (!strcmp(bytes, "GET /health HTTP/1.1")) {
            payload = "{\"ok\":true}\n";
            size = strlen(payload);
        } else if (!strcmp(bytes, "POST /echo HTTP/1.1")) {
            payload = bytes + head;
            mime = "application/octet-stream";
        } else {
            status = "404 Not Found";
            payload = "{\"error\":\"not found\"}\n";
            size = strlen(payload);
        }
        int len = snprintf(
            response, sizeof(response),
            "HTTP/1.1 %s\r\nContent-Type: %s\r\nContent-Length: %zu\r\nConnection: %s\r\n\r\n",
            status, mime, size, close ? "close" : "keep-alive");
        require(len > 0 && (size_t)len + size <= sizeof(response));
        memcpy(response + len, payload, size);
        for (size_t off = 0; off < len + size;) {
            ssize_t sent = send(fd, response + off, len + size - off, MSG_NOSIGNAL);
            require(sent > 0);
            off += (size_t)sent;
        }
        if (close)
            return;
    }
}

static void *worker(void *unused) {
    (void)unused;
    while (atomic_fetch_sub_explicit(&remaining, 1, memory_order_relaxed) > 0) {
        int fd = accept(listener, NULL, NULL);
        require(fd >= 0);
        serve(fd);
        require(!close(fd));
    }
    return NULL;
}

int main(int argc, char **argv) {
    if (argc != 2)
        return 2;
    remaining = strtol(argv[1], NULL, 10);
    if (remaining <= 0)
        return 2;
    listener = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in addr = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t len = sizeof(addr);
    require(listener >= 0 && !bind(listener, (struct sockaddr *)&addr, len) &&
            !listen(listener, 16));
    require(!getsockname(listener, (struct sockaddr *)&addr, &len));
    pthread_t threads[2];
    for (unsigned i = 0; i < 2; i++)
        require(!pthread_create(&threads[i], NULL, worker, NULL));
    printf("http://127.0.0.1:%u/\n", (unsigned)ntohs(addr.sin_port));
    require(!fflush(stdout));
    for (unsigned i = 0; i < 2; i++)
        require(!pthread_join(threads[i], NULL));
    return close(listener) != 0;
}
