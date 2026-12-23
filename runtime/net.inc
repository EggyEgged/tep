// Linux blocking sockets. The tep owners are non-Copy and close exactly once.
#include <netdb.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <sys/time.h>

static int resolve_host(const unsigned char *host, size_t len, uint64_t port,
                        int type, struct addrinfo **addresses) {
    if (port > 65535 || !len) return EINVAL;
    char *name;
    int error = terminated(host, len, &name);
    if (error) return error;
    char service[6];
    snprintf(service, sizeof service, "%u", (unsigned)port);
    struct addrinfo hints = {.ai_family = AF_UNSPEC, .ai_socktype = type,
                             .ai_flags = AI_NUMERICSERV};
    int rc = getaddrinfo(name, service, &hints, addresses);
    if (rc) error = rc == EAI_SYSTEM ? io_failure() : EADDRNOTAVAIL;
    free(name);
    return error;
}

static int open_socket(const unsigned char *host, size_t len, uint64_t port,
                       int type, int server, uint64_t *out) {
    struct addrinfo *addresses;
    int error = resolve_host(host, len, port, type, &addresses);
    if (error) return error;
    error = EADDRNOTAVAIL;
    for (struct addrinfo *a = addresses; a; a = a->ai_next) {
        int fd = socket(a->ai_family, type | SOCK_CLOEXEC, a->ai_protocol);
        if (fd < 0) { error = io_failure(); continue; }
        int rc = server ? bind(fd, a->ai_addr, a->ai_addrlen)
                        : connect(fd, a->ai_addr, a->ai_addrlen);
        if (!rc && server && type == SOCK_STREAM) rc = listen(fd, 16);
        if (!rc) { *out = (uint64_t)fd; error = 0; break; }
        error = io_failure();
        close(fd);
    }
    freeaddrinfo(addresses);
    return error;
}
int tep_rt_listen(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_STREAM, 1, out);
}
int tep_rt_connect(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_STREAM, 0, out);
}
int tep_rt_udp(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_DGRAM, 1, out);
}
int tep_rt_port(uint64_t fd, uint64_t *out) {
    struct sockaddr_storage addr;
    socklen_t len = sizeof addr;
    if (getsockname((int)fd, (struct sockaddr *)&addr, &len)) return io_failure();
    if (addr.ss_family == AF_INET) *out = ntohs(((struct sockaddr_in *)&addr)->sin_port);
    else if (addr.ss_family == AF_INET6) *out = ntohs(((struct sockaddr_in6 *)&addr)->sin6_port);
    else return EAFNOSUPPORT;
    return 0;
}
int tep_rt_close(uint64_t fd) { return close((int)fd) ? io_failure() : 0; }
int tep_rt_shutdown(uint64_t fd) { return shutdown((int)fd, SHUT_RDWR) ? io_failure() : 0; }
int tep_rt_accept(uint64_t fd, uint64_t *out) {
    int child;
    do { child = accept4((int)fd, NULL, NULL, SOCK_CLOEXEC); } while (child < 0 && errno == EINTR);
    if (child < 0) return io_failure();
    *out = (uint64_t)child;
    return 0;
}
int tep_rt_timeout(uint64_t fd, uint64_t ms) {
    struct timeval t = {(time_t)(ms / 1000), (suseconds_t)((ms % 1000) * 1000)};
    if (setsockopt((int)fd, SOL_SOCKET, SO_RCVTIMEO, &t, sizeof t) ||
        setsockopt((int)fd, SOL_SOCKET, SO_SNDTIMEO, &t, sizeof t)) return io_failure();
    return 0;
}
int tep_rt_send(uint64_t fd, const unsigned char *data, size_t n) {
    while (n) {
        ssize_t k = send((int)fd, data, n, MSG_NOSIGNAL);
        if (k < 0 && errno == EINTR) continue;
        if (k <= 0) return k ? io_failure() : EPIPE;
        data += k;
        n -= (size_t)k;
    }
    return 0;
}
int tep_rt_send_to(uint64_t fd, const unsigned char *data, size_t n,
                   const unsigned char *host, size_t len, uint64_t port) {
    struct addrinfo *addresses;
    int error = resolve_host(host, len, port, SOCK_DGRAM, &addresses);
    if (error) return error;
    error = EADDRNOTAVAIL;
    for (struct addrinfo *a = addresses; a; a = a->ai_next) {
        ssize_t k;
        do { k = sendto((int)fd, data, n, MSG_NOSIGNAL, a->ai_addr, a->ai_addrlen); }
        while (k < 0 && errno == EINTR);
        if (k >= 0) { error = (size_t)k == n ? 0 : EIO; break; }
        error = io_failure();
    }
    freeaddrinfo(addresses);
    return error;
}

static int receive(uint64_t fd, size_t limit, int flags, TepBuffer *out) {
    if (!limit || limit > 16777216) return EINVAL;
    if (!tep_rt_buffer(out, limit, 1)) return ENOMEM;
    ssize_t n;
    do { n = recv((int)fd, out->data, limit, flags); } while (n < 0 && errno == EINTR);
    if (n < 0) return finish_bytes(out, 0, io_failure());
    if ((size_t)n > limit) return finish_bytes(out, 0, EMSGSIZE);
    out->len = (size_t)n;
    return 0;
}
int tep_rt_receive(uint64_t fd, size_t limit, TepBuffer *out) {
    return receive(fd, limit, 0, out);
}
int tep_rt_datagram(uint64_t fd, size_t limit, TepBuffer *out) {
    return receive(fd, limit, MSG_TRUNC, out);
}
int tep_rt_headers(uint64_t fd, size_t limit, TepBuffer *out) {
    if (!limit || limit > 65536) return EINVAL;
    if (!tep_rt_buffer(out, limit, 1)) return ENOMEM;
    while (out->len < limit) {
        ssize_t n = recv((int)fd, out->data + out->len, 1, 0);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return finish_bytes(out, 0, n ? io_failure() : ECONNRESET);
        ++out->len;
        if (out->len >= 4 && !memcmp(out->data + out->len - 4, "\r\n\r\n", 4))
            return finish_bytes(out, 1, 0);
    }
    return finish_bytes(out, 0, EMSGSIZE);
}
