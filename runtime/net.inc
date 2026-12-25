// POSIX and Winsock sockets with monotonic deadlines, reuseaddr, nodelay, and safe close.
// The tep owners are non-Copy and use UINT64_MAX as the closed sentinel.
static const uint64_t TEP_CLOSED_FD = UINT64_MAX;

#ifdef _WIN32
#include "winsock.inc"
#else
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <sys/socket.h>
#include <sys/time.h>

typedef int TepSocket;
#define NET_INVALID (-1)
#define NET_BIND_OPT SO_REUSEADDR
#define NET_NO_SIGNAL MSG_NOSIGNAL
#define net_error io_failure
#define net_errcode(code) (code)
#define net_poll poll
#define net_close close
static TepSocket net_socket_id(uint64_t value) { return (int)value; }
static uint64_t net_value(TepSocket fd) { return (uint64_t)fd; }

static int tep_socket(int family, int type, int protocol, int nonblocking) {
#ifdef __APPLE__
    return darwin_socket(socket(family, type, protocol), nonblocking);
#else
    return socket(family, type | SOCK_CLOEXEC | (nonblocking ? SOCK_NONBLOCK : 0), protocol);
#endif
}

static int tep_accept(int fd, int nonblocking) {
#ifdef __APPLE__
    return darwin_socket(accept(fd, NULL, NULL), nonblocking);
#else
    return accept4(fd, NULL, NULL, SOCK_CLOEXEC | (nonblocking ? SOCK_NONBLOCK : 0));
#endif
}

static int net_io_error(void) {
    int e = errno ? errno : EIO;
    if (e == EAGAIN || e == EWOULDBLOCK) return ETIMEDOUT;
    return e;
}

static int net_now_ms(uint64_t *out) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) return io_failure();
    if (ts.tv_sec < 0) return EOVERFLOW;
    uint64_t sec = (uint64_t)ts.tv_sec;
    uint64_t ms = (uint64_t)(ts.tv_nsec / 1000000L);
    if (sec > (UINT64_MAX - ms) / 1000u) return EOVERFLOW;
    *out = sec * 1000u + ms;
    return 0;
}

#endif

static int net_deadline_ms(uint64_t ms, uint64_t *deadline) {
    if (!ms) {
        *deadline = UINT64_MAX;
        return 0;
    }
    uint64_t now;
    int err = net_now_ms(&now);
    if (err) return err;
    *deadline = ms > UINT64_MAX - now ? UINT64_MAX : now + ms;
    return 0;
}

static int net_remaining_ms(uint64_t deadline, int *out_ms) {
    if (deadline == UINT64_MAX) {
        *out_ms = -1;
        return 0;
    }
    uint64_t now;
    int err = net_now_ms(&now);
    if (err) return err;
    if (now >= deadline) return ETIMEDOUT;
    uint64_t rem = deadline - now;
    *out_ms = rem > (uint64_t)INT_MAX ? INT_MAX : (int)rem;
    return 0;
}

static int net_poll_fd(TepSocket fd, short events, uint64_t deadline) {
    struct pollfd pfd = {.fd = fd, .events = events, .revents = 0};
    for (;;) {
        int rem;
        int err = net_remaining_ms(deadline, &rem);
        if (err) return err;
        int rc = net_poll(&pfd, 1, rem);
        if (rc < 0) {
            if (net_error() == EINTR) continue;
            return net_error();
        }
        if (rc == 0) return ETIMEDOUT;
        return 0;
    }
}

#ifndef _WIN32
static int net_set_nonblock(int fd, int enabled) {
    int flags = fcntl(fd, F_GETFL, 0);
    if (flags < 0) return net_error();
    int next = enabled ? (flags | O_NONBLOCK) : (flags & ~O_NONBLOCK);
    if (next == flags) return 0;
    return fcntl(fd, F_SETFL, next) < 0 ? net_error() : 0;
}

#endif

static int resolve_host(const unsigned char *host, size_t len, uint64_t port,
                        int type, struct addrinfo **addresses) {
#ifdef _WIN32
    if (!InitOnceExecuteOnce(&winsock_once, start_winsock, NULL, NULL)) return EIO;
#endif
    if (port > 65535 || !len) return EINVAL;
    char *name;
    int error = terminated(host, len, &name);
    if (error) return error;
    char service[6];
    snprintf(service, sizeof service, "%u", (unsigned)port);
    struct addrinfo hints = {.ai_family = AF_UNSPEC, .ai_socktype = type,
                             .ai_flags = AI_NUMERICSERV};
    int rc = getaddrinfo(name, service, &hints, addresses);
#ifdef _WIN32
    if (rc) error = EADDRNOTAVAIL;
#else
    if (rc) error = rc == EAI_SYSTEM ? net_error() : EADDRNOTAVAIL;
#endif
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
        TepSocket fd = tep_socket(a->ai_family, type, a->ai_protocol, 0);
        if (fd == NET_INVALID) { error = net_error(); continue; }
        if (server && type == SOCK_STREAM) {
            int reuse = 1;
            if (setsockopt(fd, SOL_SOCKET, NET_BIND_OPT, (const void *)&reuse, sizeof reuse)) {
                error = net_error();
                net_close(fd);
                continue;
            }
        }
        int rc = server ? bind(fd, a->ai_addr, a->ai_addrlen)
                        : connect(fd, a->ai_addr, a->ai_addrlen);
        if (!rc && server && type == SOCK_STREAM) rc = listen(fd, 128);
        if (!rc) { *out = net_value(fd); error = 0; break; }
        error = net_error();
        net_close(fd);
    }
    freeaddrinfo(addresses);
    return error;
}

static int connect_tcp_deadline(const unsigned char *host, size_t len, uint64_t port,
                                uint64_t deadline, int keep_nonblock, TepSocket *out_fd) {
    struct addrinfo *addresses;
    int error = resolve_host(host, len, port, SOCK_STREAM, &addresses);
    if (error) return error;
    error = EADDRNOTAVAIL;
    for (struct addrinfo *a = addresses; a; a = a->ai_next) {
        if (deadline != UINT64_MAX) {
            int rem;
            int derr = net_remaining_ms(deadline, &rem);
            if (derr) { error = derr; break; }
        }
        TepSocket fd = tep_socket(a->ai_family, SOCK_STREAM, a->ai_protocol, 1);
        if (fd == NET_INVALID) { error = net_error(); continue; }
        int rc = connect(fd, a->ai_addr, a->ai_addrlen);
        if (rc < 0 && net_error() == EINPROGRESS) {
            error = net_poll_fd(fd, POLLOUT, deadline);
            if (!error) {
                int so_err = 0;
                socklen_t slen = sizeof so_err;
                if (getsockopt(fd, SOL_SOCKET, SO_ERROR, (void *)&so_err, &slen)) error = net_error();
                else error = so_err ? net_errcode(so_err) : 0;
            }
        } else if (rc < 0) {
            error = net_error();
        } else {
            error = 0;
        }
        if (!error && !keep_nonblock) error = net_set_nonblock(fd, 0);
        if (!error) {
            *out_fd = fd;
            break;
        }
        net_close(fd);
        if (error == ETIMEDOUT) break;
    }
    freeaddrinfo(addresses);
    return error;
}

static int format_sockaddr(const struct sockaddr_storage *addr, int with_port,
                           TepBuffer *ip_out, uint64_t *port_out) {
    char ip[INET6_ADDRSTRLEN];
    uint64_t port = 0;
    int is_v6 = 0;
    if (addr->ss_family == AF_INET) {
        const struct sockaddr_in *in = (const struct sockaddr_in *)addr;
        if (!inet_ntop(AF_INET, &in->sin_addr, ip, sizeof ip)) return net_error();
        port = ntohs(in->sin_port);
    } else if (addr->ss_family == AF_INET6) {
        const struct sockaddr_in6 *in6 = (const struct sockaddr_in6 *)addr;
        if (!inet_ntop(AF_INET6, &in6->sin6_addr, ip, sizeof ip)) return net_error();
        port = ntohs(in6->sin6_port);
        is_v6 = 1;
    } else {
        return EAFNOSUPPORT;
    }
    if (port_out) *port_out = port;
    if (!with_port) return copy_text(ip, ip_out);
    char buf[INET6_ADDRSTRLEN + 16];
    int n = is_v6 ? snprintf(buf, sizeof buf, "[%s]:%u", ip, (unsigned)port)
                  : snprintf(buf, sizeof buf, "%s:%u", ip, (unsigned)port);
    if (n < 0 || (size_t)n >= sizeof buf) return EOVERFLOW;
    return copy_text(buf, ip_out);
}

static int set_sock_timeval(uint64_t fd, int opt, uint64_t ms) {
    if (fd == TEP_CLOSED_FD) return EBADF;
#ifdef _WIN32
    if (ms > UINT32_MAX) return EOVERFLOW;
    DWORD t = (DWORD)ms;
#else
    struct timeval t = {(time_t)(ms / 1000u), (suseconds_t)((ms % 1000u) * 1000u)};
#endif
    return setsockopt(net_socket_id(fd), SOL_SOCKET, opt, (const void *)&t, sizeof t) ? net_error() : 0;
}

int tep_rt_listen(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_STREAM, 1, out);
}
int tep_rt_connect(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_STREAM, 0, out);
}
int tep_rt_connect_timeout(const unsigned char *p, size_t n, uint64_t port,
                           uint64_t ms, uint64_t *out) {
    uint64_t deadline;
    int err = net_deadline_ms(ms, &deadline);
    if (err) return err;
    TepSocket fd = NET_INVALID;
    err = connect_tcp_deadline(p, n, port, deadline, 0, &fd);
    if (err) return err;
    *out = net_value(fd);
    return 0;
}
int tep_rt_udp(const unsigned char *p, size_t n, uint64_t port, uint64_t *out) {
    return open_socket(p, n, port, SOCK_DGRAM, 1, out);
}
int tep_rt_port(uint64_t fd, uint64_t *out) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    struct sockaddr_storage addr;
    socklen_t len = sizeof addr;
    if (getsockname(net_socket_id(fd), (struct sockaddr *)&addr, &len)) return net_error();
    if (addr.ss_family == AF_INET) *out = ntohs(((struct sockaddr_in *)&addr)->sin_port);
    else if (addr.ss_family == AF_INET6) *out = ntohs(((struct sockaddr_in6 *)&addr)->sin6_port);
    else return EAFNOSUPPORT;
    return 0;
}
int tep_rt_local_addr(uint64_t fd, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (fd == TEP_CLOSED_FD) return EBADF;
    struct sockaddr_storage addr;
    socklen_t len = sizeof addr;
    if (getsockname(net_socket_id(fd), (struct sockaddr *)&addr, &len)) return net_error();
    return format_sockaddr(&addr, 1, out, NULL);
}
int tep_rt_peer_addr(uint64_t fd, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (fd == TEP_CLOSED_FD) return EBADF;
    struct sockaddr_storage addr;
    socklen_t len = sizeof addr;
    if (getpeername(net_socket_id(fd), (struct sockaddr *)&addr, &len)) return net_error();
    return format_sockaddr(&addr, 1, out, NULL);
}
int tep_rt_close(uint64_t fd) {
    if (fd == TEP_CLOSED_FD) return 0;
#ifdef _WIN32
    if (!(fd & NET_TAG)) return _close((int)fd) ? io_failure() : 0;
#endif
    return net_close(net_socket_id(fd)) ? net_error() : 0;
}
int tep_rt_shutdown(uint64_t fd) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    return shutdown(net_socket_id(fd), SHUT_RDWR) ? net_error() : 0;
}
int tep_rt_shutdown_how(uint64_t fd, uint64_t how) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    int mode = how == 0 ? SHUT_RD : how == 1 ? SHUT_WR : how == 2 ? SHUT_RDWR : -1;
    if (mode < 0) return EINVAL;
    return shutdown(net_socket_id(fd), mode) ? net_error() : 0;
}
int tep_rt_accept(uint64_t fd, uint64_t *out) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    TepSocket child;
    do { child = tep_accept(net_socket_id(fd), 0); } while (child == NET_INVALID && net_error() == EINTR);
    if (child == NET_INVALID) return net_io_error();
    *out = net_value(child);
    return 0;
}
int tep_rt_timeout(uint64_t fd, uint64_t ms) {
    int err = set_sock_timeval(fd, SO_RCVTIMEO, ms);
    return err ? err : set_sock_timeval(fd, SO_SNDTIMEO, ms);
}
int tep_rt_read_timeout(uint64_t fd, uint64_t ms) {
    return set_sock_timeval(fd, SO_RCVTIMEO, ms);
}
int tep_rt_write_timeout(uint64_t fd, uint64_t ms) {
    return set_sock_timeval(fd, SO_SNDTIMEO, ms);
}
int tep_rt_nodelay(uint64_t fd, uint64_t enabled) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    int flag = enabled ? 1 : 0;
    return setsockopt(net_socket_id(fd), IPPROTO_TCP, TCP_NODELAY, (const void *)&flag, sizeof flag) ? net_error() : 0;
}
int tep_rt_net_now_ms(uint64_t *out) {
    return net_now_ms(out);
}
int tep_rt_send(uint64_t fd, const unsigned char *data, size_t n) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    while (n) {
        size_t chunk = n > INT_MAX ? INT_MAX : n;
        ssize_t k = send(net_socket_id(fd), (const void *)data, chunk, NET_NO_SIGNAL);
        if (k < 0 && net_error() == EINTR) continue;
        if (k <= 0) return k ? net_io_error() : EPIPE;
        data += k;
        n -= (size_t)k;
    }
    return 0;
}
int tep_rt_send_to(uint64_t fd, const unsigned char *data, size_t n,
                   const unsigned char *host, size_t len, uint64_t port) {
    if (fd == TEP_CLOSED_FD) return EBADF;
    struct addrinfo *addresses;
    if (n > INT_MAX) return EMSGSIZE;
    int error = resolve_host(host, len, port, SOCK_DGRAM, &addresses);
    if (error) return error;
    error = EADDRNOTAVAIL;
    for (struct addrinfo *a = addresses; a; a = a->ai_next) {
        ssize_t k;
        do { k = sendto(net_socket_id(fd), (const void *)data, n, NET_NO_SIGNAL, a->ai_addr, a->ai_addrlen); }
        while (k < 0 && net_error() == EINTR);
        if (k >= 0) { error = (size_t)k == n ? 0 : EIO; break; }
        error = net_io_error();
    }
    freeaddrinfo(addresses);
    return error;
}

// The receive buffer is exactly the caller's capacity. POSIX recvmsg reports
// truncation as an output flag even on kernels without Linux's MSG_TRUNC
// input extension. Winsock reports WSAEMSGSIZE for oversized datagrams.
static ssize_t read_datagram(TepSocket fd, unsigned char *buf, size_t cap, int flags,
                             struct sockaddr_storage *peer) {
#ifdef _WIN32
    socklen_t n = sizeof(*peer);
    return recvfrom(fd, (char *)buf, (int)cap, flags, (struct sockaddr *)peer, peer ? &n : NULL);
#else
    struct iovec span = {.iov_base = buf, .iov_len = cap};
    struct msghdr msg = {.msg_name = peer, .msg_namelen = peer ? sizeof(*peer) : 0,
                         .msg_iov = &span, .msg_iovlen = 1};
    ssize_t n = recvmsg(fd, &msg, flags);
    if (n >= 0 && (msg.msg_flags & MSG_TRUNC)) {
        errno = EMSGSIZE;
        return -1;
    }
    return n;
#endif
}

static int receive(uint64_t fd, size_t limit, int datagram, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (fd == TEP_CLOSED_FD) return EBADF;
    if (!limit || limit > 16777216) return EINVAL;
    if (!grow(out, limit, 1)) return ENOMEM;
    ssize_t n;
    do {
        n = datagram ? read_datagram(net_socket_id(fd), out->data, limit, 0, NULL)
                     : recv(net_socket_id(fd), (void *)out->data, limit, 0);
    } while (n < 0 && net_error() == EINTR);
    if (n < 0) return finish_bytes(out, 0, net_io_error());
    if ((size_t)n > limit) return finish_bytes(out, 0, EMSGSIZE);
    out->len = (size_t)n;
    return 0;
}
int tep_rt_receive(uint64_t fd, size_t limit, TepBuffer *out) {
    return receive(fd, limit, 0, out);
}
int tep_rt_datagram(uint64_t fd, size_t limit, TepBuffer *out) {
    return receive(fd, limit, 1, out);
}

// Matches the LLVM tuple (Vec[u8], String, u64) in check/host_net.rs.
typedef struct {
    TepBuffer data;
    TepBuffer addr;
    uint64_t port;
} TepDatagram;

static int finish_datagram(TepDatagram *out, int error) {
    if (error) {
        tep_rt_free(out->data.data);
        tep_rt_free(out->addr.data);
        tep_rt_buffer(&out->data, 0, 1);
        tep_rt_buffer(&out->addr, 0, 1);
        out->port = 0;
    }
    return error;
}

int tep_rt_datagram_from(uint64_t fd, size_t limit, TepDatagram *out) {
    tep_rt_buffer(&out->data, 0, 1);
    tep_rt_buffer(&out->addr, 0, 1);
    out->port = 0;
    if (fd == TEP_CLOSED_FD) return EBADF;
    if (!limit || limit > 16777216) return EINVAL;
    if (!grow(&out->data, limit, 1)) return ENOMEM;
    struct sockaddr_storage ss;
    ssize_t n;
    do {
        n = read_datagram(net_socket_id(fd), out->data.data, limit, 0, &ss);
    } while (n < 0 && net_error() == EINTR);
    if (n < 0) return finish_datagram(out, net_io_error());
    if ((size_t)n > limit) return finish_datagram(out, EMSGSIZE);
    out->data.len = (size_t)n;
    int err = format_sockaddr(&ss, 0, &out->addr, &out->port);
    return finish_datagram(out, err);
}

// Read exact HTTP header block up to "\r\n\r\n" using chunked MSG_PEEK + recv
// so trailing body bytes remain untouched in the kernel receive queue.
static int headers_impl(uint64_t fd, size_t limit, uint64_t deadline, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (fd == TEP_CLOSED_FD) return EBADF;
    if (!limit || limit > 1048576) return EINVAL;
    unsigned char peek[4096];
    while (out->len < limit) {
        size_t want = limit - out->len;
        if (want > sizeof peek) want = sizeof peek;
        if (deadline != UINT64_MAX) {
            int perr = net_poll_fd(net_socket_id(fd), POLLIN, deadline);
            if (perr) return finish_bytes(out, 0, perr);
        }
        ssize_t n;
        do { n = recv(net_socket_id(fd), (void *)(peek), want, MSG_PEEK); } while (n < 0 && net_error() == EINTR);
        if (n <= 0) return finish_bytes(out, 0, n ? net_io_error() : ECONNRESET);
        size_t tail_len = out->len < 3 ? out->len : 3;
        unsigned char tail[3];
        if (tail_len) memcpy(tail, out->data + out->len - tail_len, tail_len);
        size_t total = tail_len + (size_t)n;
        size_t found_end = 0;
        for (size_t i = 0; i + 4 <= total; ++i) {
            unsigned char b0 = i < tail_len ? tail[i] : peek[i - tail_len];
            unsigned char b1 = i + 1 < tail_len ? tail[i + 1] : peek[i + 1 - tail_len];
            unsigned char b2 = i + 2 < tail_len ? tail[i + 2] : peek[i + 2 - tail_len];
            unsigned char b3 = i + 3 < tail_len ? tail[i + 3] : peek[i + 3 - tail_len];
            if (b0 == '\r' && b1 == '\n' && b2 == '\r' && b3 == '\n') {
                found_end = (i + 4) - tail_len;
                break;
            }
        }
        size_t consume = found_end ? found_end : (size_t)n;
        if (!grow(out, consume, 1)) return finish_bytes(out, 0, ENOMEM);
        size_t got = 0;
        while (got < consume) {
            if (deadline != UINT64_MAX) {
                int perr = net_poll_fd(net_socket_id(fd), POLLIN, deadline);
                if (perr) return finish_bytes(out, 0, perr);
            }
            ssize_t k = recv(net_socket_id(fd), (void *)(out->data + out->len + got), consume - got, 0);
            if (k < 0 && net_error() == EINTR) continue;
            if (k <= 0) return finish_bytes(out, 0, k ? net_io_error() : ECONNRESET);
            got += (size_t)k;
        }
        out->len += consume;
        if (found_end) return finish_bytes(out, 1, 0);
    }
    return finish_bytes(out, 0, EMSGSIZE);
}
int tep_rt_headers(uint64_t fd, size_t limit, TepBuffer *out) {
    return headers_impl(fd, limit, UINT64_MAX, out);
}
int tep_rt_headers_timeout(uint64_t fd, size_t limit, uint64_t ms, TepBuffer *out) {
    uint64_t deadline;
    int err = net_deadline_ms(ms, &deadline);
    if (err) {
        tep_rt_buffer(out, 0, 1);
        return err;
    }
    return headers_impl(fd, limit, deadline, out);
}
