#ifndef TEP_RUNTIME_ASYNC_IO_INC
#define TEP_RUNTIME_ASYNC_IO_INC

// Non-blocking epoll-driven TCP/UDP/TLS futures and cancellation-safe
// blocking-pool filesystem/process futures for tep's async runtime.
//
// Included by runtime/host.c after io.inc, net.inc, tls.inc, process.inc,
// and async.inc. Reuses dlopen'd OpenSSL (tls.inc) so non-TLS binaries never
// require -lssl/-lcrypto.

#ifndef _WIN32
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>
#endif

// ---------------------------------------------------------------------------
// Result-slot writers (ABI offsets supplied by emit/async_io.rs)
// ---------------------------------------------------------------------------

static void tep_async_io_write_err(void *out, size_t err_off, int err) {
    if (!out) return;
    unsigned char *dst = (unsigned char *)out;
    dst[0] = 1;
    int32_t code = (int32_t)(err ? err : EIO);
    memcpy(dst + err_off, &code, sizeof(code));
}

static void tep_async_io_write_ok_unit(void *out) {
    if (!out) return;
    ((unsigned char *)out)[0] = 0;
}

static void tep_async_io_write_ok_u64(void *out, size_t ok_off, uint64_t val) {
    if (!out) return;
    unsigned char *dst = (unsigned char *)out;
    dst[0] = 0;
    memcpy(dst + ok_off, &val, sizeof(val));
}

static void tep_async_io_write_ok_usize(void *out, size_t ok_off, size_t val) {
    if (!out) return;
    unsigned char *dst = (unsigned char *)out;
    dst[0] = 0;
    memcpy(dst + ok_off, &val, sizeof(val));
}

static void tep_async_io_write_ok_buf(void *out, size_t ok_off, TepBuffer *buf) {
    if (!out) {
        tep_rt_free(buf->data);
        tep_rt_buffer(buf, 0, 1);
        return;
    }
    unsigned char *dst = (unsigned char *)out;
    dst[0] = 0;
    memcpy(dst + ok_off, buf, sizeof(*buf));
    tep_rt_buffer(buf, 0, 1);
}

static int tep_async_io_check_fd(uint64_t fd, int *out_fd) {
    if (fd == TEP_CLOSED_FD || fd > (uint64_t)INT_MAX) return EBADF;
    *out_fd = (int)fd;
    return 0;
}

// Futures can be moved, queued or polled after the source handle closes.
// Hold an independent descriptor for the same open file description.
static int tep_async_io_dup_fd(uint64_t src, uint64_t *out) {
    *out = TEP_CLOSED_FD;
    int fd;
    int err = tep_async_io_check_fd(src, &fd);
    if (err) return err;
    int copy;
#ifdef _WIN32
    copy = _dup(fd);
#else
    do { copy = fcntl(fd, F_DUPFD_CLOEXEC, 0); } while (copy < 0 && errno == EINTR);
#endif
    if (copy < 0) return io_failure();
    *out = (uint64_t)copy;
    return 0;
}

static int tep_async_io_dup_bytes(const unsigned char *src, size_t len, unsigned char **out) {
    *out = NULL;
    if (!len) return 0;
    if (!src) return EINVAL;
    unsigned char *copy = (unsigned char *)malloc(len);
    if (!copy) return ENOMEM;
    memcpy(copy, src, len);
    *out = copy;
    return 0;
}

#ifndef _WIN32
static int tep_async_io_dup_cstr(const unsigned char *src, size_t len, char **out) {
    *out = NULL;
    if (len == SIZE_MAX || (len && (!src || memchr(src, 0, len)))) return EINVAL;
    char *copy = (char *)malloc(len + 1);
    if (!copy) return ENOMEM;
    if (len) memcpy(copy, src, len);
    copy[len] = '\0';
    *out = copy;
    return 0;
}

#endif

static int tep_async_io_dup_buf_list(const TepBuffer *src, size_t count,
                                     TepBuffer **out_list, size_t *out_count) {
    *out_list = NULL;
    *out_count = 0;
    if (!count) return 0;
    if (!src || count > SIZE_MAX / sizeof(TepBuffer)) return EINVAL;
    TepBuffer *list = (TepBuffer *)calloc(count, sizeof(TepBuffer));
    if (!list) return ENOMEM;
    for (size_t i = 0; i < count; ++i) {
        if (!tep_rt_buffer(&list[i], 0, 1)) {
            for (size_t j = 0; j < i; ++j) tep_rt_free(list[j].data);
            free(list);
            return ENOMEM;
        }
        if (src[i].len && !tep_rt_append(&list[i], src[i].data, src[i].len, 1)) {
            for (size_t j = 0; j <= i; ++j) tep_rt_free(list[j].data);
            free(list);
            return ENOMEM;
        }
    }
    *out_list = list;
    *out_count = count;
    return 0;
}

static void tep_async_io_free_buf_list(TepBuffer *list, size_t count) {
    if (!list) return;
    for (size_t i = 0; i < count; ++i) tep_rt_free(list[i].data);
    free(list);
}

#ifdef _WIN32
int tep_rt_async_fd_close(uint64_t fd) { return tep_rt_close(fd); }
int tep_rt_async_process_reap(uint64_t pid) {
    uint64_t status;
    (void)tep_rt_child_kill(pid);
    int err = tep_rt_child_wait(pid, &status);
    return err == ECHILD ? 0 : err;
}
#else
static void tep_async_io_close_reactor_fd(int fd) {
    if (fd < 0) return;
    (void)tep_rt_async_reactor_deregister_fd(fd);
    close(fd);
}

// Clear any stale epoll entry left behind if an earlier fd with the same integer
// number was closed outside the active runtime context (e.g. between block_on calls).
static void tep_async_io_reset_fd(int fd) {
    if (fd >= 0) (void)tep_rt_async_reactor_deregister_fd(fd);
}

// ---------------------------------------------------------------------------
// Sync close / reap helpers invoked via Builtin::Host
// ---------------------------------------------------------------------------

int tep_rt_async_fd_close(uint64_t fd) {
    if (fd == TEP_CLOSED_FD) return 0;
    int real_fd = -1;
    int err = tep_async_io_check_fd(fd, &real_fd);
    if (err) return err;
    (void)tep_rt_async_reactor_deregister_fd(real_fd);
    return close(real_fd) ? io_failure() : 0;
}

int tep_rt_async_process_reap(uint64_t pid) {
    pid_t p = -1;
    int err = check_pid(pid, &p);
    if (err) return err;
    (void)kill(p, SIGKILL);
    int code = 0;
    while (waitpid(p, &code, 0) == -1) {
        if (errno == EINTR) continue;
        if (errno == ECHILD) return 0;
        return io_failure();
    }
    return 0;
}

// ---------------------------------------------------------------------------
// Non-blocking DNS resolution helper (IP literal fast path + blocking pool)
// ---------------------------------------------------------------------------

typedef struct TepAsyncIoDnsShared {
    _Atomic size_t refs;
    _Atomic int done;
    char *host;
    uint64_t port;
    int socktype;
    struct addrinfo *res;
    int err;
} TepAsyncIoDnsShared;

typedef struct TepAsyncIoDns {
    int state; // 0 = not started, 1 = pending pool, 2 = ready, -1 = error
    int err;
    int has_lit;
    struct sockaddr_storage lit_addr;
    socklen_t lit_len;
    int lit_family;
    int lit_proto;
    int lit_consumed;
    TepAsyncIoDnsShared *shared;
    struct addrinfo *cursor;
} TepAsyncIoDns;

static void tep_async_io_dns_shared_release(TepAsyncIoDnsShared *sh) {
    if (!sh) return;
    if (atomic_fetch_sub_explicit(&sh->refs, 1, memory_order_acq_rel) != 1) return;
    if (sh->res) freeaddrinfo(sh->res);
    free(sh->host);
    free(sh);
}

static void tep_async_io_dns_work(void *arg) {
    TepAsyncIoDnsShared *sh = (TepAsyncIoDnsShared *)arg;
    char service[6];
    snprintf(service, sizeof(service), "%u", (unsigned)sh->port);
    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = sh->socktype;
    hints.ai_flags = AI_NUMERICSERV;
    struct addrinfo *res = NULL;
    int rc = getaddrinfo(sh->host, service, &hints, &res);
    if (rc != 0) {
        sh->err = (rc == EAI_SYSTEM) ? io_failure() : EADDRNOTAVAIL;
    } else {
        sh->res = res;
        sh->err = 0;
    }
    atomic_store_explicit(&sh->done, 1, memory_order_release);
}

static void tep_async_io_dns_cleanup(void *arg) {
    tep_async_io_dns_shared_release((TepAsyncIoDnsShared *)arg);
}

static void tep_async_io_dns_destroy(TepAsyncIoDns *dns) {
    if (!dns) return;
    if (dns->shared) {
        tep_async_io_dns_shared_release(dns->shared);
        dns->shared = NULL;
    }
    dns->cursor = NULL;
}

// Returns 1 when resolved (check *err_out), 0 when Pending.
static int tep_async_io_dns_poll(TepAsyncIoDns *dns, void *cx,
                                 const char *host, size_t host_len,
                                 uint64_t port, int socktype, int *err_out) {
    if (dns->state == 2) {
        *err_out = 0;
        return 1;
    }
    if (dns->state == -1) {
        *err_out = dns->err;
        return 1;
    }
    if (dns->state == 0) {
        if (!host_len || port > 65535 || !host) {
            dns->state = -1;
            dns->err = EINVAL;
            *err_out = EINVAL;
            return 1;
        }
        // Fast path for IPv4/IPv6 literals avoids a worker-pool hop.
        struct in_addr v4;
        struct in6_addr v6;
        if (inet_pton(AF_INET, host, &v4) == 1) {
            struct sockaddr_in *in = (struct sockaddr_in *)&dns->lit_addr;
            memset(in, 0, sizeof(*in));
            in->sin_family = AF_INET;
            in->sin_port = htons((uint16_t)port);
            in->sin_addr = v4;
            dns->lit_len = sizeof(*in);
            dns->lit_family = AF_INET;
            dns->lit_proto = (socktype == SOCK_DGRAM) ? IPPROTO_UDP : IPPROTO_TCP;
            dns->has_lit = 1;
            dns->state = 2;
            *err_out = 0;
            return 1;
        }
        if (inet_pton(AF_INET6, host, &v6) == 1) {
            struct sockaddr_in6 *in6 = (struct sockaddr_in6 *)&dns->lit_addr;
            memset(in6, 0, sizeof(*in6));
            in6->sin6_family = AF_INET6;
            in6->sin6_port = htons((uint16_t)port);
            in6->sin6_addr = v6;
            dns->lit_len = sizeof(*in6);
            dns->lit_family = AF_INET6;
            dns->lit_proto = (socktype == SOCK_DGRAM) ? IPPROTO_UDP : IPPROTO_TCP;
            dns->has_lit = 1;
            dns->state = 2;
            *err_out = 0;
            return 1;
        }
        TepAsyncIoDnsShared *sh = (TepAsyncIoDnsShared *)calloc(1, sizeof(*sh));
        if (!sh) {
            dns->state = -1;
            dns->err = ENOMEM;
            *err_out = ENOMEM;
            return 1;
        }
        sh->host = (char *)malloc(host_len + 1);
        if (!sh->host) {
            free(sh);
            dns->state = -1;
            dns->err = ENOMEM;
            *err_out = ENOMEM;
            return 1;
        }
        memcpy(sh->host, host, host_len + 1);
        sh->port = port;
        sh->socktype = socktype;
        atomic_init(&sh->done, 0);
        atomic_init(&sh->refs, 2); // 1 for future, 1 for worker
        dns->shared = sh;
        dns->state = 1;
        void *wk = tep_rt_async_cx_waker(cx);
        if (tep_rt_async_submit_blocking(tep_async_io_dns_work, sh,
                                         tep_async_io_dns_cleanup, wk) != 0) {
            int saved = errno ? errno : EIO;
            dns->state = -1;
            dns->err = saved;
            *err_out = saved;
            return 1;
        }
    }
    if (!atomic_load_explicit(&dns->shared->done, memory_order_acquire)) {
        return 0;
    }
    if (dns->shared->err != 0) {
        dns->state = -1;
        dns->err = dns->shared->err;
        *err_out = dns->err;
        return 1;
    }
    dns->cursor = dns->shared->res;
    dns->state = 2;
    *err_out = 0;
    return 1;
}

static int tep_async_io_dns_next(TepAsyncIoDns *dns, int *family, int *proto,
                                 const struct sockaddr **addr, socklen_t *addrlen) {
    if (dns->has_lit) {
        if (dns->lit_consumed) return 0;
        dns->lit_consumed = 1;
        *family = dns->lit_family;
        *proto = dns->lit_proto;
        *addr = (const struct sockaddr *)&dns->lit_addr;
        *addrlen = dns->lit_len;
        return 1;
    }
    if (!dns->cursor) return 0;
    struct addrinfo *a = dns->cursor;
    dns->cursor = a->ai_next;
    *family = a->ai_family;
    *proto = a->ai_protocol;
    *addr = a->ai_addr;
    *addrlen = a->ai_addrlen;
    return 1;
}

// ---------------------------------------------------------------------------
// Async TCP: listen, accept, connect, read, write_all, read_headers, shutdown
// ---------------------------------------------------------------------------

typedef struct TepAsyncIoTcpListenState {
    char *host;
    size_t host_len;
    uint64_t port;
    int init_err;
    size_t ok_off;
    size_t err_off;
    TepAsyncIoDns dns;
} TepAsyncIoTcpListenState;

static void tep_async_io_tcp_listen_drop(void *raw) {
    TepAsyncIoTcpListenState *s = (TepAsyncIoTcpListenState *)raw;
    tep_async_io_dns_destroy(&s->dns);
    free(s->host);
    free(s);
}

static uint8_t tep_async_io_tcp_listen_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpListenState *s = (TepAsyncIoTcpListenState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    int dns_err = 0;
    if (!tep_async_io_dns_poll(&s->dns, cx, s->host, s->host_len, s->port, SOCK_STREAM, &dns_err)) {
        return 0;
    }
    if (dns_err) {
        tep_async_io_write_err(out, s->err_off, dns_err);
        return 1;
    }
    int err = EADDRNOTAVAIL;
    int family = 0, proto = 0;
    const struct sockaddr *addr = NULL;
    socklen_t addrlen = 0;
    while (tep_async_io_dns_next(&s->dns, &family, &proto, &addr, &addrlen)) {
        int fd = tep_socket(family, SOCK_STREAM, proto, 1);
        if (fd < 0) {
            err = io_failure();
            continue;
        }
        int reuse = 1;
        if (setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &reuse, sizeof(reuse)) != 0) {
            err = io_failure();
            close(fd);
            continue;
        }
        if (bind(fd, addr, addrlen) == 0 && listen(fd, 128) == 0) {
            tep_async_io_reset_fd(fd);
            tep_async_io_write_ok_u64(out, s->ok_off, (uint64_t)fd);
            return 1;
        }
        err = io_failure();
        close(fd);
    }
    tep_async_io_write_err(out, s->err_off, err);
    return 1;
}

static const void *const tep_async_io_tcp_listen_vtable[2] = {
    (const void *)tep_async_io_tcp_listen_drop,
    (const void *)tep_async_io_tcp_listen_poll,
};

void tep_rt_async_tcp_listen_new(const unsigned char *host, size_t host_len, uint64_t port,
                                 size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTcpListenState *s = (TepAsyncIoTcpListenState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp listen allocation failed");
    s->port = port;
    s->host_len = host_len;
    s->ok_off = ok_off;
    s->err_off = err_off;
    s->init_err = tep_async_io_dup_cstr(host, host_len, &s->host);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_listen_vtable;
}

typedef struct TepAsyncIoTcpAcceptState {
    uint64_t listener_fd;
    size_t ok_off;
    int init_err;
    size_t err_off;
} TepAsyncIoTcpAcceptState;

static void tep_async_io_tcp_accept_drop(void *raw) {
    TepAsyncIoTcpAcceptState *s = (TepAsyncIoTcpAcceptState *)raw;
    (void)tep_rt_async_fd_close(s->listener_fd);
    free(s);
}

static uint8_t tep_async_io_tcp_accept_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpAcceptState *s = (TepAsyncIoTcpAcceptState *)raw;
    int lfd = -1;
    int err = s->init_err ? s->init_err : tep_async_io_check_fd(s->listener_fd, &lfd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    for (;;) {
        int cfd = tep_accept(lfd, 1);
        if (cfd >= 0) {
            tep_async_io_reset_fd(cfd);
            tep_async_io_write_ok_u64(out, s->ok_off, (uint64_t)cfd);
            return 1;
        }
        int e = errno ? errno : EIO;
        if (e == EINTR || e == ECONNABORTED) continue;
        if (e == EAGAIN || e == EWOULDBLOCK) {
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, lfd, EPOLLIN, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tep_async_io_write_err(out, s->err_off, e);
        return 1;
    }
}

static const void *const tep_async_io_tcp_accept_vtable[2] = {
    (const void *)tep_async_io_tcp_accept_drop,
    (const void *)tep_async_io_tcp_accept_poll,
};

void tep_rt_async_tcp_accept_new(uint64_t listener_fd, size_t ok_off, size_t err_off,
                                 TepAsyncFuture *out_fut) {
    TepAsyncIoTcpAcceptState *s = (TepAsyncIoTcpAcceptState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp accept allocation failed");
    s->init_err = tep_async_io_dup_fd(listener_fd, &s->listener_fd);
    s->ok_off = ok_off;
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_accept_vtable;
}

typedef struct TepAsyncIoTcpConnectState {
    char *host;
    size_t host_len;
    uint64_t port;
    int init_err;
    int fd;
    int connecting;
    int last_err;
    size_t ok_off;
    size_t err_off;
    TepAsyncIoDns dns;
} TepAsyncIoTcpConnectState;

static void tep_async_io_tcp_connect_drop(void *raw) {
    TepAsyncIoTcpConnectState *s = (TepAsyncIoTcpConnectState *)raw;
    if (s->fd >= 0) {
        tep_async_io_close_reactor_fd(s->fd);
        s->fd = -1;
    }
    tep_async_io_dns_destroy(&s->dns);
    free(s->host);
    free(s);
}

static uint8_t tep_async_io_tcp_connect_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpConnectState *s = (TepAsyncIoTcpConnectState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    int dns_err = 0;
    if (!tep_async_io_dns_poll(&s->dns, cx, s->host, s->host_len, s->port, SOCK_STREAM, &dns_err)) {
        return 0;
    }
    if (dns_err) {
        tep_async_io_write_err(out, s->err_off, dns_err);
        return 1;
    }
    for (;;) {
        if (s->connecting) {
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, s->fd, EPOLLOUT, &ready);
            if (wrc == 0) return 0;
            if (wrc < 0) {
                int e = errno ? errno : EIO;
                tep_async_io_close_reactor_fd(s->fd);
                s->fd = -1;
                s->connecting = 0;
                tep_async_io_write_err(out, s->err_off, e);
                return 1;
            }
            int so_err = 0;
            socklen_t slen = sizeof(so_err);
            if (getsockopt(s->fd, SOL_SOCKET, SO_ERROR, &so_err, &slen) != 0) {
                so_err = io_failure();
            }
            if (so_err == 0) {
                int fd = s->fd;
                s->fd = -1;
                s->connecting = 0;
                tep_async_io_write_ok_u64(out, s->ok_off, (uint64_t)fd);
                return 1;
            }
            s->last_err = so_err;
            tep_async_io_close_reactor_fd(s->fd);
            s->fd = -1;
            s->connecting = 0;
        }
        int family = 0, proto = 0;
        const struct sockaddr *addr = NULL;
        socklen_t addrlen = 0;
        if (!tep_async_io_dns_next(&s->dns, &family, &proto, &addr, &addrlen)) {
            tep_async_io_write_err(out, s->err_off, s->last_err ? s->last_err : EADDRNOTAVAIL);
            return 1;
        }
        int fd = tep_socket(family, SOCK_STREAM, proto, 1);
        if (fd < 0) {
            s->last_err = io_failure();
            continue;
        }
        tep_async_io_reset_fd(fd);
        int rc = connect(fd, addr, addrlen);
        if (rc == 0) {
            tep_async_io_write_ok_u64(out, s->ok_off, (uint64_t)fd);
            return 1;
        }
        int e = errno ? errno : EIO;
        if (e == EINPROGRESS) {
            s->fd = fd;
            s->connecting = 1;
            continue;
        }
        s->last_err = e;
        close(fd);
    }
}

static const void *const tep_async_io_tcp_connect_vtable[2] = {
    (const void *)tep_async_io_tcp_connect_drop,
    (const void *)tep_async_io_tcp_connect_poll,
};

void tep_rt_async_tcp_connect_new(const unsigned char *host, size_t host_len, uint64_t port,
                                  size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTcpConnectState *s = (TepAsyncIoTcpConnectState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp connect allocation failed");
    s->fd = -1;
    s->port = port;
    s->host_len = host_len;
    s->last_err = EADDRNOTAVAIL;
    s->ok_off = ok_off;
    s->err_off = err_off;
    s->init_err = tep_async_io_dup_cstr(host, host_len, &s->host);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_connect_vtable;
}

typedef struct TepAsyncIoTcpReadState {
    uint64_t fd;
    size_t limit;
    size_t ok_off;
    int init_err;
    size_t err_off;
} TepAsyncIoTcpReadState;

static void tep_async_io_tcp_read_drop(void *raw) {
    TepAsyncIoTcpReadState *s = (TepAsyncIoTcpReadState *)raw;
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_tcp_read_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpReadState *s = (TepAsyncIoTcpReadState *)raw;
    int fd = -1;
    int err = s->init_err ? s->init_err : tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    if (!s->limit || s->limit > 16777216u) {
        tep_async_io_write_err(out, s->err_off, EINVAL);
        return 1;
    }
    unsigned char stack_buf[8192];
    size_t first_want = s->limit < sizeof(stack_buf) ? s->limit : sizeof(stack_buf);
    for (;;) {
        ssize_t n = recv(fd, stack_buf, first_want, MSG_DONTWAIT);
        if (n < 0) {
            int e = errno ? errno : EIO;
            if (e == EINTR) continue;
            if (e == EAGAIN || e == EWOULDBLOCK) {
                uint64_t ready = 0;
                int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLIN, &ready);
                if (wrc == 1) continue;
                if (wrc == 0) return 0;
                tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
                return 1;
            }
            tep_async_io_write_err(out, s->err_off, e);
            return 1;
        }
        TepBuffer buf;
        if (!tep_rt_buffer(&buf, (size_t)n, 1)) {
            tep_async_io_write_err(out, s->err_off, ENOMEM);
            return 1;
        }
        if (n > 0 && !tep_rt_append(&buf, stack_buf, (size_t)n, 1)) {
            tep_rt_free(buf.data);
            tep_async_io_write_err(out, s->err_off, ENOMEM);
            return 1;
        }
        if ((size_t)n == sizeof(stack_buf) && s->limit > buf.len) {
            size_t extra_want = s->limit - buf.len;
            if (extra_want > 57344u) extra_want = 57344u;
            if (grow(&buf, extra_want, 1)) {
                ssize_t m;
                do {
                    m = recv(fd, buf.data + buf.len, extra_want, MSG_DONTWAIT);
                } while (m < 0 && errno == EINTR);
                if (m > 0) buf.len += (size_t)m;
            }
        }
        tep_async_io_write_ok_buf(out, s->ok_off, &buf);
        return 1;
    }
}

static const void *const tep_async_io_tcp_read_vtable[2] = {
    (const void *)tep_async_io_tcp_read_drop,
    (const void *)tep_async_io_tcp_read_poll,
};

void tep_rt_async_tcp_read_new(uint64_t fd, size_t limit, size_t ok_off, size_t err_off,
                               TepAsyncFuture *out_fut) {
    TepAsyncIoTcpReadState *s = (TepAsyncIoTcpReadState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp read allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    s->limit = limit;
    s->ok_off = ok_off;
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_read_vtable;
}

typedef struct TepAsyncIoTcpWriteState {
    uint64_t fd;
    size_t len;
    size_t sent;
    size_t err_off;
    int init_err;
    unsigned char buf[];
} TepAsyncIoTcpWriteState;

static void tep_async_io_tcp_write_drop(void *raw) {
    TepAsyncIoTcpWriteState *s = (TepAsyncIoTcpWriteState *)raw;
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_tcp_write_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpWriteState *s = (TepAsyncIoTcpWriteState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    int fd = -1;
    int err = tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    while (s->sent < s->len) {
        ssize_t k = send(fd, s->buf + s->sent, s->len - s->sent, MSG_NOSIGNAL | MSG_DONTWAIT);
        if (k > 0) {
            s->sent += (size_t)k;
            continue;
        }
        if (k == 0) {
            tep_async_io_write_err(out, s->err_off, EPIPE);
            return 1;
        }
        int e = errno ? errno : EIO;
        if (e == EINTR) continue;
        if (e == EAGAIN || e == EWOULDBLOCK) {
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLOUT, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tep_async_io_write_err(out, s->err_off, e);
        return 1;
    }
    tep_async_io_write_ok_unit(out);
    return 1;
}

static const void *const tep_async_io_tcp_write_vtable[2] = {
    (const void *)tep_async_io_tcp_write_drop,
    (const void *)tep_async_io_tcp_write_poll,
};

// A future may outlive the source stream and both input buffers. Duplicate
// the descriptor and copy directly into the final pinned allocation. The
// unchanged poll loop tracks one contiguous offset across both slices.
void tep_rt_async_tcp_write_pair_new(uint64_t fd, const unsigned char *a, size_t an,
                                     const unsigned char *b, size_t bn,
                                     size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTcpWriteState *s = NULL;
    int err = 0;
    if ((an && !a) || (bn && !b)) err = EINVAL;
    else if (an > SIZE_MAX - bn || an + bn > PTRDIFF_MAX - sizeof(*s)) err = ENOMEM;
    else if (!(s = malloc(sizeof(*s) + an + bn))) err = ENOMEM;
    // Preserve the fallible payload copy even when the combined block fails.
    if (!s) s = malloc(sizeof(*s));
    if (!s) tep_async_panic("async tcp write allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    if (!s->init_err) s->init_err = err;
    s->len = s->init_err ? 0 : an + bn;
    s->sent = 0;
    s->err_off = err_off;
    if (!s->init_err) {
        if (an) memcpy(s->buf, a, an);
        if (bn) memcpy(s->buf + an, b, bn);
    }
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_write_vtable;
}

void tep_rt_async_tcp_write_all_new(uint64_t fd, const unsigned char *data, size_t len,
                                    size_t err_off, TepAsyncFuture *out_fut) {
    tep_rt_async_tcp_write_pair_new(fd, data, len, NULL, 0, err_off, out_fut);
}

typedef struct TepAsyncIoTcpHeadersState {
    uint64_t fd;
    size_t limit;
    size_t consume_rem;
    int found_end;
    TepBuffer buf;
    size_t ok_off;
    int init_err;
    size_t err_off;
} TepAsyncIoTcpHeadersState;

static void tep_async_io_tcp_headers_drop(void *raw) {
    TepAsyncIoTcpHeadersState *s = (TepAsyncIoTcpHeadersState *)raw;
    tep_rt_free(s->buf.data);
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_tcp_headers_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTcpHeadersState *s = (TepAsyncIoTcpHeadersState *)raw;
    int fd = -1;
    int err = s->init_err ? s->init_err : tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    if (!s->limit || s->limit > 1048576u) {
        tep_async_io_write_err(out, s->err_off, EINVAL);
        return 1;
    }
    unsigned char peek[4096];
    for (;;) {
        if (s->consume_rem > 0) {
            if (!grow(&s->buf, s->consume_rem, 1)) {
                tep_async_io_write_err(out, s->err_off, ENOMEM);
                return 1;
            }
            ssize_t k = recv(fd, s->buf.data + s->buf.len, s->consume_rem, MSG_DONTWAIT);
            if (k < 0) {
                int e = errno ? errno : EIO;
                if (e == EINTR) continue;
                if (e == EAGAIN || e == EWOULDBLOCK) {
                    uint64_t ready = 0;
                    int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLIN, &ready);
                    if (wrc == 1) continue;
                    if (wrc == 0) return 0;
                    tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
                    return 1;
                }
                tep_async_io_write_err(out, s->err_off, e);
                return 1;
            }
            if (k == 0) {
                tep_async_io_write_err(out, s->err_off, ECONNRESET);
                return 1;
            }
            s->buf.len += (size_t)k;
            s->consume_rem -= (size_t)k;
            if (s->consume_rem == 0 && s->found_end) {
                int uerr = finish_bytes(&s->buf, 1, 0);
                if (uerr) {
                    tep_async_io_write_err(out, s->err_off, uerr);
                    return 1;
                }
                tep_async_io_write_ok_buf(out, s->ok_off, &s->buf);
                return 1;
            }
            continue;
        }
        if (s->buf.len >= s->limit) {
            tep_async_io_write_err(out, s->err_off, EMSGSIZE);
            return 1;
        }
        size_t want = s->limit - s->buf.len;
        if (want > sizeof(peek)) want = sizeof(peek);
        ssize_t n = recv(fd, peek, want, MSG_PEEK | MSG_DONTWAIT);
        if (n < 0) {
            int e = errno ? errno : EIO;
            if (e == EINTR) continue;
            if (e == EAGAIN || e == EWOULDBLOCK) {
                uint64_t ready = 0;
                int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLIN, &ready);
                if (wrc == 1) continue;
                if (wrc == 0) return 0;
                tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
                return 1;
            }
            tep_async_io_write_err(out, s->err_off, e);
            return 1;
        }
        if (n == 0) {
            tep_async_io_write_err(out, s->err_off, ECONNRESET);
            return 1;
        }
        size_t found_end = net_header_end(&s->buf, peek, (size_t)n);
        s->consume_rem = found_end ? found_end : (size_t)n;
        s->found_end = found_end ? 1 : 0;
    }
}

static const void *const tep_async_io_tcp_headers_vtable[2] = {
    (const void *)tep_async_io_tcp_headers_drop,
    (const void *)tep_async_io_tcp_headers_poll,
};

void tep_rt_async_tcp_read_headers_new(uint64_t fd, size_t limit, size_t ok_off, size_t err_off,
                                       TepAsyncFuture *out_fut) {
    TepAsyncIoTcpHeadersState *s = (TepAsyncIoTcpHeadersState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp read_headers allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    s->limit = limit;
    s->ok_off = ok_off;
    s->err_off = err_off;
    tep_rt_buffer(&s->buf, 0, 1);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_headers_vtable;
}

typedef struct TepAsyncIoTcpShutdownState {
    uint64_t fd;
    int init_err;
    size_t err_off;
} TepAsyncIoTcpShutdownState;

static void tep_async_io_tcp_shutdown_drop(void *raw) {
    TepAsyncIoTcpShutdownState *s = (TepAsyncIoTcpShutdownState *)raw;
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_tcp_shutdown_poll(void *raw, void *cx, void *out) {
    (void)cx;
    TepAsyncIoTcpShutdownState *s = (TepAsyncIoTcpShutdownState *)raw;
    int fd = -1;
    int err = s->init_err ? s->init_err : tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    if (shutdown(fd, SHUT_RDWR) != 0) {
        tep_async_io_write_err(out, s->err_off, io_failure());
        return 1;
    }
    tep_async_io_write_ok_unit(out);
    return 1;
}

static const void *const tep_async_io_tcp_shutdown_vtable[2] = {
    (const void *)tep_async_io_tcp_shutdown_drop,
    (const void *)tep_async_io_tcp_shutdown_poll,
};

void tep_rt_async_tcp_shutdown_new(uint64_t fd, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTcpShutdownState *s = (TepAsyncIoTcpShutdownState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tcp shutdown allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tcp_shutdown_vtable;
}

// ---------------------------------------------------------------------------
// Async UDP: bind, send_to, recv_from
// ---------------------------------------------------------------------------

typedef struct TepAsyncIoUdpBindState {
    char *host;
    size_t host_len;
    uint64_t port;
    int init_err;
    size_t ok_off;
    size_t err_off;
    TepAsyncIoDns dns;
} TepAsyncIoUdpBindState;

static void tep_async_io_udp_bind_drop(void *raw) {
    TepAsyncIoUdpBindState *s = (TepAsyncIoUdpBindState *)raw;
    tep_async_io_dns_destroy(&s->dns);
    free(s->host);
    free(s);
}

static uint8_t tep_async_io_udp_bind_poll(void *raw, void *cx, void *out) {
    TepAsyncIoUdpBindState *s = (TepAsyncIoUdpBindState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    int dns_err = 0;
    if (!tep_async_io_dns_poll(&s->dns, cx, s->host, s->host_len, s->port, SOCK_DGRAM, &dns_err)) {
        return 0;
    }
    if (dns_err) {
        tep_async_io_write_err(out, s->err_off, dns_err);
        return 1;
    }
    int err = EADDRNOTAVAIL;
    int family = 0, proto = 0;
    const struct sockaddr *addr = NULL;
    socklen_t addrlen = 0;
    while (tep_async_io_dns_next(&s->dns, &family, &proto, &addr, &addrlen)) {
        int fd = tep_socket(family, SOCK_DGRAM, proto, 1);
        if (fd < 0) {
            err = io_failure();
            continue;
        }
        if (bind(fd, addr, addrlen) == 0) {
            tep_async_io_reset_fd(fd);
            tep_async_io_write_ok_u64(out, s->ok_off, (uint64_t)fd);
            return 1;
        }
        err = io_failure();
        close(fd);
    }
    tep_async_io_write_err(out, s->err_off, err);
    return 1;
}

static const void *const tep_async_io_udp_bind_vtable[2] = {
    (const void *)tep_async_io_udp_bind_drop,
    (const void *)tep_async_io_udp_bind_poll,
};

void tep_rt_async_udp_bind_new(const unsigned char *host, size_t host_len, uint64_t port,
                               size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoUdpBindState *s = (TepAsyncIoUdpBindState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async udp bind allocation failed");
    s->port = port;
    s->host_len = host_len;
    s->ok_off = ok_off;
    s->err_off = err_off;
    s->init_err = tep_async_io_dup_cstr(host, host_len, &s->host);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_udp_bind_vtable;
}

typedef struct TepAsyncIoUdpSendState {
    uint64_t fd;
    unsigned char *buf;
    size_t len;
    char *host;
    size_t host_len;
    uint64_t port;
    int init_err;
    int has_cur;
    struct sockaddr_storage cur_addr;
    socklen_t cur_len;
    int last_err;
    size_t err_off;
    TepAsyncIoDns dns;
} TepAsyncIoUdpSendState;

static void tep_async_io_udp_send_drop(void *raw) {
    TepAsyncIoUdpSendState *s = (TepAsyncIoUdpSendState *)raw;
    tep_async_io_dns_destroy(&s->dns);
    free(s->buf);
    free(s->host);
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_udp_send_poll(void *raw, void *cx, void *out) {
    TepAsyncIoUdpSendState *s = (TepAsyncIoUdpSendState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    int fd = -1;
    int err = tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    int dns_err = 0;
    if (!tep_async_io_dns_poll(&s->dns, cx, s->host, s->host_len, s->port, SOCK_DGRAM, &dns_err)) {
        return 0;
    }
    if (dns_err) {
        tep_async_io_write_err(out, s->err_off, dns_err);
        return 1;
    }
    for (;;) {
        if (!s->has_cur) {
            int family = 0, proto = 0;
            const struct sockaddr *addr = NULL;
            socklen_t addrlen = 0;
            if (!tep_async_io_dns_next(&s->dns, &family, &proto, &addr, &addrlen)) {
                tep_async_io_write_err(out, s->err_off, s->last_err ? s->last_err : EADDRNOTAVAIL);
                return 1;
            }
            if (addrlen > sizeof(s->cur_addr)) {
                s->last_err = EAFNOSUPPORT;
                continue;
            }
            memcpy(&s->cur_addr, addr, addrlen);
            s->cur_len = addrlen;
            s->has_cur = 1;
        }
        ssize_t k = sendto(fd, s->buf, s->len, MSG_NOSIGNAL | MSG_DONTWAIT,
                           (const struct sockaddr *)&s->cur_addr, s->cur_len);
        if (k >= 0) {
            if ((size_t)k == s->len) {
                tep_async_io_write_ok_unit(out);
            } else {
                tep_async_io_write_err(out, s->err_off, EIO);
            }
            return 1;
        }
        int e = errno ? errno : EIO;
        if (e == EINTR) continue;
        if (e == EAGAIN || e == EWOULDBLOCK) {
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLOUT, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        s->last_err = e;
        s->has_cur = 0;
    }
}

static const void *const tep_async_io_udp_send_vtable[2] = {
    (const void *)tep_async_io_udp_send_drop,
    (const void *)tep_async_io_udp_send_poll,
};

void tep_rt_async_udp_send_to_new(uint64_t fd, const unsigned char *data, size_t len,
                                  const unsigned char *host, size_t host_len, uint64_t port,
                                  size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoUdpSendState *s = (TepAsyncIoUdpSendState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async udp send_to allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    s->len = len;
    s->host_len = host_len;
    s->port = port;
    s->last_err = EADDRNOTAVAIL;
    s->err_off = err_off;
    if (!s->init_err) s->init_err = tep_async_io_dup_bytes(data, len, &s->buf);
    if (!s->init_err) s->init_err = tep_async_io_dup_cstr(host, host_len, &s->host);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_udp_send_vtable;
}

typedef struct TepAsyncIoUdpRecvState {
    uint64_t fd;
    size_t limit;
    size_t ok_data_off;
    size_t ok_addr_off;
    size_t ok_port_off;
    int init_err;
    size_t err_off;
} TepAsyncIoUdpRecvState;

static void tep_async_io_udp_recv_drop(void *raw) {
    TepAsyncIoUdpRecvState *s = (TepAsyncIoUdpRecvState *)raw;
    (void)tep_rt_async_fd_close(s->fd);
    free(s);
}

static uint8_t tep_async_io_udp_recv_poll(void *raw, void *cx, void *out) {
    TepAsyncIoUdpRecvState *s = (TepAsyncIoUdpRecvState *)raw;
    int fd = -1;
    int err = s->init_err ? s->init_err : tep_async_io_check_fd(s->fd, &fd);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
        return 1;
    }
    if (!s->limit || s->limit > 16777216u) {
        tep_async_io_write_err(out, s->err_off, EINVAL);
        return 1;
    }
    for (;;) {
        // Peek 1 byte first so waiting tasks keep zero heap buffer allocated.
        unsigned char probe = 0;
        ssize_t peek = recvfrom(fd, &probe, 1, MSG_PEEK | MSG_DONTWAIT, NULL, NULL);
        if (peek < 0) {
            int e = errno ? errno : EIO;
            if (e == EINTR) continue;
            if (e == EAGAIN || e == EWOULDBLOCK) {
                uint64_t ready = 0;
                int wrc = tep_rt_async_reactor_wait_fd(cx, fd, EPOLLIN, &ready);
                if (wrc == 1) continue;
                if (wrc == 0) return 0;
                tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
                return 1;
            }
            tep_async_io_write_err(out, s->err_off, e);
            return 1;
        }
        TepBuffer data;
        TepBuffer addr;
        tep_rt_buffer(&data, 0, 1);
        tep_rt_buffer(&addr, 0, 1);
        // A peek indicates readiness only. A competing receiver can change
        // the next datagram and some kernels report only the single byte.
        if (!grow(&data, s->limit, 1)) {
            tep_async_io_write_err(out, s->err_off, ENOMEM);
            return 1;
        }
        struct sockaddr_storage ss;
        ssize_t n;
        do {
            n = read_datagram(fd, data.data, s->limit, MSG_DONTWAIT, &ss);
        } while (n < 0 && errno == EINTR);
        if (n < 0) {
            int e = errno ? errno : EIO;
            tep_rt_free(data.data);
            if (e == EAGAIN || e == EWOULDBLOCK) continue;
            tep_async_io_write_err(out, s->err_off, e);
            return 1;
        }
        if ((size_t)n > s->limit) {
            tep_rt_free(data.data);
            tep_async_io_write_err(out, s->err_off, EMSGSIZE);
            return 1;
        }
        data.len = (size_t)n;
        uint64_t port = 0;
        int ferr = format_sockaddr(&ss, 0, &addr, &port);
        if (ferr) {
            tep_rt_free(data.data);
            tep_rt_free(addr.data);
            tep_async_io_write_err(out, s->err_off, ferr);
            return 1;
        }
        if (out) {
            unsigned char *dst = (unsigned char *)out;
            dst[0] = 0;
            memcpy(dst + s->ok_data_off, &data, sizeof(data));
            memcpy(dst + s->ok_addr_off, &addr, sizeof(addr));
            memcpy(dst + s->ok_port_off, &port, sizeof(port));
        } else {
            tep_rt_free(data.data);
            tep_rt_free(addr.data);
        }
        return 1;
    }
}

static const void *const tep_async_io_udp_recv_vtable[2] = {
    (const void *)tep_async_io_udp_recv_drop,
    (const void *)tep_async_io_udp_recv_poll,
};

void tep_rt_async_udp_recv_from_new(uint64_t fd, size_t limit,
                                    size_t ok_data_off, size_t ok_addr_off, size_t ok_port_off,
                                    size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoUdpRecvState *s = (TepAsyncIoUdpRecvState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async udp recv_from allocation failed");
    s->init_err = tep_async_io_dup_fd(fd, &s->fd);
    s->limit = limit;
    s->ok_data_off = ok_data_off;
    s->ok_addr_off = ok_addr_off;
    s->ok_port_off = ok_port_off;
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_udp_recv_vtable;
}

// ---------------------------------------------------------------------------
// Async TLS (OpenSSL non-blocking state machines using tls.inc dlopen table)
// ---------------------------------------------------------------------------

typedef struct TepAsyncTlsObj {
    _Atomic size_t refs;
    pthread_mutex_t mu;
    int closed;
    int fd;
    TepSsl *ssl;
    TepSslCtx *ctx;
    uint64_t id;
    int kind; // 1 = stream, 2 = acceptor
} TepAsyncTlsObj;

static pthread_mutex_t tep_async_tls_lock = PTHREAD_MUTEX_INITIALIZER;
static TepAsyncTlsObj **tep_async_tls_slots = NULL;
static size_t tep_async_tls_cap = 0;
static size_t tep_async_tls_live = 0;
static uint64_t tep_async_tls_next_id = 1;

static TepAsyncTlsObj *tep_async_tls_obj_new(int kind, int fd, TepSsl *ssl, TepSslCtx *ctx) {
    TepAsyncTlsObj *obj = (TepAsyncTlsObj *)calloc(1, sizeof(*obj));
    if (!obj) return NULL;
    if (pthread_mutex_init(&obj->mu, NULL) != 0) {
        free(obj);
        return NULL;
    }
    atomic_init(&obj->refs, 1);
    obj->kind = kind;
    obj->fd = fd;
    obj->ssl = ssl;
    obj->ctx = ctx;
    return obj;
}

static void tep_async_tls_obj_release(TepAsyncTlsObj *obj) {
    if (!obj) return;
    if (atomic_fetch_sub_explicit(&obj->refs, 1, memory_order_acq_rel) != 1) return;
    int fd = obj->fd;
    obj->fd = -1;
    if (fd >= 0) tep_async_io_close_reactor_fd(fd);
    if (tls_init_state == 1) {
        tls_api.ERR_clear_error();
        if (obj->ssl) tls_api.SSL_free(obj->ssl);
        if (obj->ctx) tls_api.SSL_CTX_free(obj->ctx);
    }
    pthread_mutex_destroy(&obj->mu);
    free(obj);
}

static int tep_async_tls_insert(TepAsyncTlsObj *obj, uint64_t *out_id) {
    pthread_mutex_lock(&tep_async_tls_lock);
    size_t idx = tep_async_tls_cap;
    for (size_t i = 0; i < tep_async_tls_cap; ++i) {
        if (!tep_async_tls_slots[i]) {
            idx = i;
            break;
        }
    }
    if (idx == tep_async_tls_cap) {
        size_t next_cap = tep_async_tls_cap ? tep_async_tls_cap * 2 : 16;
        if (next_cap <= tep_async_tls_cap || next_cap > SIZE_MAX / sizeof(TepAsyncTlsObj *)) {
            pthread_mutex_unlock(&tep_async_tls_lock);
            return ENOMEM;
        }
        TepAsyncTlsObj **grown =
            (TepAsyncTlsObj **)realloc(tep_async_tls_slots, next_cap * sizeof(TepAsyncTlsObj *));
        if (!grown) {
            pthread_mutex_unlock(&tep_async_tls_lock);
            return ENOMEM;
        }
        for (size_t i = tep_async_tls_cap; i < next_cap; ++i) grown[i] = NULL;
        tep_async_tls_slots = grown;
        tep_async_tls_cap = next_cap;
    }
    uint64_t id = tep_async_tls_next_id++;
    if (tep_async_tls_next_id == 0 || tep_async_tls_next_id == TEP_CLOSED_FD) {
        tep_async_tls_next_id = 1;
    }
    obj->id = id;
    tep_async_tls_slots[idx] = obj;
    ++tep_async_tls_live;
    *out_id = id;
    pthread_mutex_unlock(&tep_async_tls_lock);
    return 0;
}

static TepAsyncTlsObj *tep_async_tls_acquire(uint64_t id, int expected_kind) {
    if (!id || id == TEP_CLOSED_FD) return NULL;
    pthread_mutex_lock(&tep_async_tls_lock);
    for (size_t i = 0; i < tep_async_tls_cap; ++i) {
        TepAsyncTlsObj *obj = tep_async_tls_slots[i];
        if (obj && obj->id == id && (expected_kind == 0 || obj->kind == expected_kind)) {
            atomic_fetch_add_explicit(&obj->refs, 1, memory_order_relaxed);
            pthread_mutex_unlock(&tep_async_tls_lock);
            return obj;
        }
    }
    pthread_mutex_unlock(&tep_async_tls_lock);
    return NULL;
}

static TepAsyncTlsObj *tep_async_tls_take(uint64_t id) {
    if (!id || id == TEP_CLOSED_FD) return NULL;
    pthread_mutex_lock(&tep_async_tls_lock);
    for (size_t i = 0; i < tep_async_tls_cap; ++i) {
        TepAsyncTlsObj *obj = tep_async_tls_slots[i];
        if (obj && obj->id == id) {
            tep_async_tls_slots[i] = NULL;
            if (tep_async_tls_live) --tep_async_tls_live;
            if (!tep_async_tls_live) {
                free(tep_async_tls_slots);
                tep_async_tls_slots = NULL;
                tep_async_tls_cap = 0;
            }
            pthread_mutex_unlock(&tep_async_tls_lock);
            return obj;
        }
    }
    pthread_mutex_unlock(&tep_async_tls_lock);
    return NULL;
}

static int tep_async_tls_err(const TepSsl *ssl, int rc, int saved_errno, int eof_ok) {
    int ssl_err = tls_api.SSL_get_error(ssl, rc);
    if (ssl_err == TEP_SSL_ERROR_WANT_READ || ssl_err == TEP_SSL_ERROR_WANT_WRITE) {
        return -ssl_err;
    }
    if (ssl_err == TEP_SSL_ERROR_ZERO_RETURN) {
        return eof_ok ? 0 : ECONNRESET;
    }
    if (ssl_err == TEP_SSL_ERROR_SYSCALL) {
        if (saved_errno) return saved_errno;
        return ECONNRESET;
    }
    return EPROTO;
}

// Sync TLS host helpers invoked via Builtin::Host
int tep_rt_async_tls_bind(const unsigned char *addr, size_t addr_len, uint64_t port,
                          const unsigned char *cert, size_t cert_len,
                          const unsigned char *key, size_t key_len, uint64_t *out) {
    *out = TEP_CLOSED_FD;
    int err = tls_ensure_init();
    if (err) return err;
    if (!addr_len || !cert_len || !key_len || port > 65535) return EINVAL;

    char *cert_c = NULL;
    char *key_c = NULL;
    err = tep_async_io_dup_cstr(cert, cert_len, &cert_c);
    if (err) return err;
    err = tep_async_io_dup_cstr(key, key_len, &key_c);
    if (err) {
        free(cert_c);
        return err;
    }

    TepSslCtx *ctx = NULL;
    int lfd = -1;
    ctx = tls_api.SSL_CTX_new(tls_api.TLS_server_method());
    if (!ctx) {
        err = ENOMEM;
        goto fail;
    }
    if (tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_SET_MIN_PROTO_VERSION, TEP_TLS1_2_VERSION, NULL) != 1) {
        err = EPROTO;
        goto fail;
    }
    if (tls_api.SSL_CTX_use_certificate_chain_file(ctx, cert_c) != 1) {
        err = tls_file_exists_errno(cert_c, EINVAL);
        goto fail;
    }
    if (tls_api.SSL_CTX_use_PrivateKey_file(ctx, key_c, TEP_X509_FILETYPE_PEM) != 1) {
        err = tls_file_exists_errno(key_c, EINVAL);
        goto fail;
    }
    if (tls_api.SSL_CTX_check_private_key(ctx) != 1) {
        err = EINVAL;
        goto fail;
    }
    uint64_t raw_fd = TEP_CLOSED_FD;
    err = open_socket(addr, addr_len, port, SOCK_STREAM, 1, &raw_fd);
    if (err) goto fail;
    lfd = (int)raw_fd;
    err = net_set_nonblock(lfd, 1);
    if (err) goto fail;
    tep_async_io_reset_fd(lfd);

    TepAsyncTlsObj *obj = tep_async_tls_obj_new(2, lfd, NULL, ctx);
    if (!obj) {
        err = ENOMEM;
        goto fail;
    }
    lfd = -1;
    ctx = NULL;
    err = tep_async_tls_insert(obj, out);
    if (err) {
        tep_async_tls_obj_release(obj);
        goto fail;
    }
    free(key_c);
    free(cert_c);
    return 0;

fail:
    tls_api.ERR_clear_error();
    tls_free_resources(NULL, ctx, lfd);
    free(key_c);
    free(cert_c);
    return err;
}

int tep_rt_async_tls_port(uint64_t handle, uint64_t *out) {
    *out = 0;
    TepAsyncTlsObj *obj = tep_async_tls_acquire(handle, 0);
    if (!obj) return EBADF;
    pthread_mutex_lock(&obj->mu);
    int fd = obj->closed ? -1 : obj->fd;
    pthread_mutex_unlock(&obj->mu);
    int err = (fd < 0) ? EBADF : tep_rt_port((uint64_t)fd, out);
    tep_async_tls_obj_release(obj);
    return err;
}

int tep_rt_async_tls_local_addr(uint64_t handle, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    TepAsyncTlsObj *obj = tep_async_tls_acquire(handle, 0);
    if (!obj) return EBADF;
    pthread_mutex_lock(&obj->mu);
    int fd = obj->closed ? -1 : obj->fd;
    pthread_mutex_unlock(&obj->mu);
    int err = (fd < 0) ? EBADF : tep_rt_local_addr((uint64_t)fd, out);
    tep_async_tls_obj_release(obj);
    return err;
}

int tep_rt_async_tls_peer_addr(uint64_t handle, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    TepAsyncTlsObj *obj = tep_async_tls_acquire(handle, 1);
    if (!obj) return EBADF;
    pthread_mutex_lock(&obj->mu);
    int fd = obj->closed ? -1 : obj->fd;
    pthread_mutex_unlock(&obj->mu);
    int err = (fd < 0) ? EBADF : tep_rt_peer_addr((uint64_t)fd, out);
    tep_async_tls_obj_release(obj);
    return err;
}

int tep_rt_async_tls_close(uint64_t handle) {
    TepAsyncTlsObj *obj = tep_async_tls_take(handle);
    if (!obj) return 0;
    pthread_mutex_lock(&obj->mu);
    obj->closed = 1;
    int fd = obj->fd;
    obj->fd = -1;
    pthread_mutex_unlock(&obj->mu);
    if (fd >= 0) tep_async_io_close_reactor_fd(fd);
    tep_async_tls_obj_release(obj);
    return 0;
}

typedef struct TepAsyncIoTlsConnectState {
    char *host;
    size_t host_len;
    uint64_t port;
    int use_ca;
    char *ca;
    size_t ca_len;
    int init_err;
    int phase; // 0 = dns/init, 1 = tcp connect, 2 = ssl handshake
    int fd;
    int connecting;
    int last_err;
    TepSslCtx *ctx;
    TepSsl *ssl;
    size_t ok_off;
    size_t err_off;
    TepAsyncIoDns dns;
} TepAsyncIoTlsConnectState;

static void tep_async_io_tls_connect_drop(void *raw) {
    TepAsyncIoTlsConnectState *s = (TepAsyncIoTlsConnectState *)raw;
    if (s->fd >= 0) {
        tep_async_io_close_reactor_fd(s->fd);
        s->fd = -1;
    }
    if (tls_init_state == 1) {
        tls_api.ERR_clear_error();
        if (s->ssl) tls_api.SSL_free(s->ssl);
        if (s->ctx) tls_api.SSL_CTX_free(s->ctx);
    }
    tep_async_io_dns_destroy(&s->dns);
    free(s->ca);
    free(s->host);
    free(s);
}

static int tep_async_io_tls_setup_client(TepAsyncIoTlsConnectState *s) {
    TepSslCtx *ctx = tls_api.SSL_CTX_new(tls_api.TLS_client_method());
    if (!ctx) return ENOMEM;
    if (tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_SET_MIN_PROTO_VERSION, TEP_TLS1_2_VERSION, NULL) != 1) {
        tls_api.SSL_CTX_free(ctx);
        return EPROTO;
    }
    // Certificate verification is unconditionally enforced on client contexts.
    tls_api.SSL_CTX_set_verify(ctx, TEP_SSL_VERIFY_PEER, NULL);
    if (s->use_ca) {
        if (tls_api.SSL_CTX_load_verify_locations(ctx, s->ca, NULL) != 1) {
            int e = tls_file_exists_errno(s->ca, EINVAL);
            tls_api.SSL_CTX_free(ctx);
            return e;
        }
    } else if (tls_api.SSL_CTX_set_default_verify_paths(ctx) != 1) {
        tls_api.SSL_CTX_free(ctx);
        return EIO;
    }
    TepSsl *ssl = tls_api.SSL_new(ctx);
    if (!ssl) {
        tls_api.SSL_CTX_free(ctx);
        return ENOMEM;
    }
    if (tls_api.SSL_set_fd(ssl, s->fd) != 1) {
        tls_api.SSL_free(ssl);
        tls_api.SSL_CTX_free(ctx);
        return EIO;
    }
    TepX509VerifyParam *param = tls_api.SSL_get0_param(ssl);
    if (!param) {
        tls_api.SSL_free(ssl);
        tls_api.SSL_CTX_free(ctx);
        return EIO;
    }
    if (tls_is_ip_literal(s->host)) {
        if (tls_api.X509_VERIFY_PARAM_set1_ip_asc(param, s->host) != 1) {
            tls_api.SSL_free(ssl);
            tls_api.SSL_CTX_free(ctx);
            return EINVAL;
        }
    } else {
        if (tls_api.X509_VERIFY_PARAM_set1_host(param, s->host, strlen(s->host)) != 1) {
            tls_api.SSL_free(ssl);
            tls_api.SSL_CTX_free(ctx);
            return EINVAL;
        }
        if (tls_api.SSL_ctrl(ssl, TEP_SSL_CTRL_SET_TLSEXT_HOSTNAME,
                             TEP_TLSEXT_NAMETYPE_host_name, (void *)s->host) != 1) {
            tls_api.SSL_free(ssl);
            tls_api.SSL_CTX_free(ctx);
            return EINVAL;
        }
    }
    s->ctx = ctx;
    s->ssl = ssl;
    return 0;
}

static uint8_t tep_async_io_tls_connect_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTlsConnectState *s = (TepAsyncIoTlsConnectState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    if (s->phase == 0) {
        int err = tls_ensure_init();
        if (err) {
            tep_async_io_write_err(out, s->err_off, err);
            return 1;
        }
        if (!s->host_len || s->port > 65535 || (s->use_ca && !s->ca_len)) {
            tep_async_io_write_err(out, s->err_off, EINVAL);
            return 1;
        }
        int dns_err = 0;
        if (!tep_async_io_dns_poll(&s->dns, cx, s->host, s->host_len, s->port,
                                   SOCK_STREAM, &dns_err)) {
            return 0;
        }
        if (dns_err) {
            tep_async_io_write_err(out, s->err_off, dns_err);
            return 1;
        }
        s->phase = 1;
    }
    if (s->phase == 1) {
        for (;;) {
            if (s->connecting) {
                uint64_t ready = 0;
                int wrc = tep_rt_async_reactor_wait_fd(cx, s->fd, EPOLLOUT, &ready);
                if (wrc == 0) return 0;
                if (wrc < 0) {
                    int e = errno ? errno : EIO;
                    tep_async_io_close_reactor_fd(s->fd);
                    s->fd = -1;
                    s->connecting = 0;
                    tep_async_io_write_err(out, s->err_off, e);
                    return 1;
                }
                int so_err = 0;
                socklen_t slen = sizeof(so_err);
                if (getsockopt(s->fd, SOL_SOCKET, SO_ERROR, &so_err, &slen) != 0) {
                    so_err = io_failure();
                }
                if (so_err == 0) {
                    s->connecting = 0;
                    int serr = tep_async_io_tls_setup_client(s);
                    if (serr) {
                        tls_api.ERR_clear_error();
                        tep_async_io_close_reactor_fd(s->fd);
                        s->fd = -1;
                        tep_async_io_write_err(out, s->err_off, serr);
                        return 1;
                    }
                    s->phase = 2;
                    break;
                }
                s->last_err = so_err;
                tep_async_io_close_reactor_fd(s->fd);
                s->fd = -1;
                s->connecting = 0;
            }
            int family = 0, proto = 0;
            const struct sockaddr *addr = NULL;
            socklen_t addrlen = 0;
            if (!tep_async_io_dns_next(&s->dns, &family, &proto, &addr, &addrlen)) {
                tep_async_io_write_err(out, s->err_off, s->last_err ? s->last_err : EADDRNOTAVAIL);
                return 1;
            }
            int fd = tep_socket(family, SOCK_STREAM, proto, 1);
            if (fd < 0) {
                s->last_err = io_failure();
                continue;
            }
            tep_async_io_reset_fd(fd);
            int rc = connect(fd, addr, addrlen);
            if (rc == 0) {
                s->fd = fd;
                int serr = tep_async_io_tls_setup_client(s);
                if (serr) {
                    tls_api.ERR_clear_error();
                    close(s->fd);
                    s->fd = -1;
                    tep_async_io_write_err(out, s->err_off, serr);
                    return 1;
                }
                s->phase = 2;
                break;
            }
            int e = errno ? errno : EIO;
            if (e == EINPROGRESS) {
                s->fd = fd;
                s->connecting = 1;
                continue;
            }
            s->last_err = e;
            close(fd);
        }
    }
    for (;;) {
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int rc = tls_api.SSL_connect(s->ssl);
        int saved = errno;
        tls_sigpipe_unblock(&g);
        if (rc == 1) {
            if (tls_api.SSL_get_verify_result(s->ssl) != TEP_X509_V_OK) {
                tls_api.ERR_clear_error();
                tep_async_io_write_err(out, s->err_off, EPROTO);
                return 1;
            }
            TepAsyncTlsObj *obj = tep_async_tls_obj_new(1, s->fd, s->ssl, s->ctx);
            if (!obj) {
                tep_async_io_write_err(out, s->err_off, ENOMEM);
                return 1;
            }
            s->fd = -1;
            s->ssl = NULL;
            s->ctx = NULL;
            uint64_t id = 0;
            int ierr = tep_async_tls_insert(obj, &id);
            if (ierr) {
                tep_async_tls_obj_release(obj);
                tep_async_io_write_err(out, s->err_off, ierr);
                return 1;
            }
            tep_async_io_write_ok_u64(out, s->ok_off, id);
            return 1;
        }
        int e = tep_async_tls_err(s->ssl, rc, saved, 0);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            uint32_t ev = (e == -TEP_SSL_ERROR_WANT_READ) ? EPOLLIN : EPOLLOUT;
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, s->fd, ev, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tls_api.ERR_clear_error();
        tep_async_io_write_err(out, s->err_off, e ? e : EPROTO);
        return 1;
    }
}

static const void *const tep_async_io_tls_connect_vtable[2] = {
    (const void *)tep_async_io_tls_connect_drop,
    (const void *)tep_async_io_tls_connect_poll,
};

void tep_rt_async_tls_connect_new(const unsigned char *host, size_t host_len, uint64_t port,
                                  uint64_t use_ca, const unsigned char *ca, size_t ca_len,
                                  size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTlsConnectState *s = (TepAsyncIoTlsConnectState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tls connect allocation failed");
    s->fd = -1;
    s->port = port;
    s->host_len = host_len;
    s->use_ca = use_ca ? 1 : 0;
    s->ca_len = ca_len;
    s->last_err = EADDRNOTAVAIL;
    s->ok_off = ok_off;
    s->err_off = err_off;
    s->init_err = tep_async_io_dup_cstr(host, host_len, &s->host);
    if (!s->init_err && s->use_ca) {
        s->init_err = tep_async_io_dup_cstr(ca, ca_len, &s->ca);
    }
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tls_connect_vtable;
}

typedef struct TepAsyncIoTlsAcceptState {
    TepAsyncTlsObj *acc;
    int phase; // 0 = accept, 1 = handshake
    int cfd;
    TepSsl *ssl;
    size_t ok_off;
    size_t err_off;
} TepAsyncIoTlsAcceptState;

static void tep_async_io_tls_accept_drop(void *raw) {
    TepAsyncIoTlsAcceptState *s = (TepAsyncIoTlsAcceptState *)raw;
    if (s->cfd >= 0) {
        tep_async_io_close_reactor_fd(s->cfd);
        s->cfd = -1;
    }
    if (s->ssl && tls_init_state == 1) {
        tls_api.ERR_clear_error();
        tls_api.SSL_free(s->ssl);
        s->ssl = NULL;
    }
    tep_async_tls_obj_release(s->acc);
    free(s);
}

static uint8_t tep_async_io_tls_accept_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTlsAcceptState *s = (TepAsyncIoTlsAcceptState *)raw;
    if (!s->acc) {
        tep_async_io_write_err(out, s->err_off, EBADF);
        return 1;
    }
    if (s->phase == 0) {
        for (;;) {
            pthread_mutex_lock(&s->acc->mu);
            int lfd = s->acc->closed ? -1 : s->acc->fd;
            pthread_mutex_unlock(&s->acc->mu);
            if (lfd < 0) {
                tep_async_io_write_err(out, s->err_off, EBADF);
                return 1;
            }
            int cfd = tep_accept(lfd, 1);
            if (cfd >= 0) {
                tep_async_io_reset_fd(cfd);
                TepSsl *ssl = tls_api.SSL_new(s->acc->ctx);
                if (!ssl) {
                    close(cfd);
                    tep_async_io_write_err(out, s->err_off, ENOMEM);
                    return 1;
                }
                if (tls_api.SSL_set_fd(ssl, cfd) != 1) {
                    tls_api.SSL_free(ssl);
                    close(cfd);
                    tep_async_io_write_err(out, s->err_off, EIO);
                    return 1;
                }
                s->cfd = cfd;
                s->ssl = ssl;
                s->phase = 1;
                break;
            }
            int e = errno ? errno : EIO;
            if (e == EINTR || e == ECONNABORTED) continue;
            if (e == EAGAIN || e == EWOULDBLOCK) {
                uint64_t ready = 0;
                int wrc = tep_rt_async_reactor_wait_fd(cx, lfd, EPOLLIN, &ready);
                if (wrc == 1) continue;
                if (wrc == 0) return 0;
                tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
                return 1;
            }
            tep_async_io_write_err(out, s->err_off, e);
            return 1;
        }
    }
    for (;;) {
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int rc = tls_api.SSL_accept(s->ssl);
        int saved = errno;
        tls_sigpipe_unblock(&g);
        if (rc == 1) {
            TepAsyncTlsObj *obj = tep_async_tls_obj_new(1, s->cfd, s->ssl, NULL);
            if (!obj) {
                tep_async_io_write_err(out, s->err_off, ENOMEM);
                return 1;
            }
            s->cfd = -1;
            s->ssl = NULL;
            uint64_t id = 0;
            int ierr = tep_async_tls_insert(obj, &id);
            if (ierr) {
                tep_async_tls_obj_release(obj);
                tep_async_io_write_err(out, s->err_off, ierr);
                return 1;
            }
            tep_async_io_write_ok_u64(out, s->ok_off, id);
            return 1;
        }
        int e = tep_async_tls_err(s->ssl, rc, saved, 0);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            uint32_t ev = (e == -TEP_SSL_ERROR_WANT_READ) ? EPOLLIN : EPOLLOUT;
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, s->cfd, ev, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tls_api.ERR_clear_error();
        tep_async_io_write_err(out, s->err_off, e ? e : EPROTO);
        return 1;
    }
}

static const void *const tep_async_io_tls_accept_vtable[2] = {
    (const void *)tep_async_io_tls_accept_drop,
    (const void *)tep_async_io_tls_accept_poll,
};

void tep_rt_async_tls_accept_new(uint64_t acc_handle, size_t ok_off, size_t err_off,
                                 TepAsyncFuture *out_fut) {
    TepAsyncIoTlsAcceptState *s = (TepAsyncIoTlsAcceptState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tls accept allocation failed");
    s->cfd = -1;
    s->ok_off = ok_off;
    s->err_off = err_off;
    s->acc = tep_async_tls_acquire(acc_handle, 2);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tls_accept_vtable;
}

typedef struct TepAsyncIoTlsReadState {
    TepAsyncTlsObj *obj;
    size_t limit;
    size_t ok_off;
    size_t err_off;
} TepAsyncIoTlsReadState;

static void tep_async_io_tls_read_drop(void *raw) {
    TepAsyncIoTlsReadState *s = (TepAsyncIoTlsReadState *)raw;
    tep_async_tls_obj_release(s->obj);
    free(s);
}

static uint8_t tep_async_io_tls_read_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTlsReadState *s = (TepAsyncIoTlsReadState *)raw;
    if (!s->obj) {
        tep_async_io_write_err(out, s->err_off, EBADF);
        return 1;
    }
    if (!s->limit || s->limit > 16777216u) {
        tep_async_io_write_err(out, s->err_off, EINVAL);
        return 1;
    }
    unsigned char stack_buf[8192];
    size_t want = s->limit < sizeof(stack_buf) ? s->limit : sizeof(stack_buf);
    for (;;) {
        pthread_mutex_lock(&s->obj->mu);
        if (s->obj->closed || s->obj->fd < 0) {
            pthread_mutex_unlock(&s->obj->mu);
            tep_async_io_write_err(out, s->err_off, EBADF);
            return 1;
        }
        int fd = s->obj->fd;
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int n = tls_api.SSL_read(s->obj->ssl, stack_buf, (int)want);
        int saved = errno;
        tls_sigpipe_unblock(&g);
        if (n > 0) {
            pthread_mutex_unlock(&s->obj->mu);
            TepBuffer buf;
            if (!tep_rt_buffer(&buf, (size_t)n, 1) ||
                !tep_rt_append(&buf, stack_buf, (size_t)n, 1)) {
                tep_rt_free(buf.data);
                tep_async_io_write_err(out, s->err_off, ENOMEM);
                return 1;
            }
            tep_async_io_write_ok_buf(out, s->ok_off, &buf);
            return 1;
        }
        int e = tep_async_tls_err(s->obj->ssl, n, saved, 1);
        pthread_mutex_unlock(&s->obj->mu);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            uint32_t ev = (e == -TEP_SSL_ERROR_WANT_READ) ? EPOLLIN : EPOLLOUT;
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, fd, ev, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        if (e == 0) {
            TepBuffer empty;
            tep_rt_buffer(&empty, 0, 1);
            tep_async_io_write_ok_buf(out, s->ok_off, &empty);
            return 1;
        }
        tls_api.ERR_clear_error();
        tep_async_io_write_err(out, s->err_off, e);
        return 1;
    }
}

static const void *const tep_async_io_tls_read_vtable[2] = {
    (const void *)tep_async_io_tls_read_drop,
    (const void *)tep_async_io_tls_read_poll,
};

void tep_rt_async_tls_read_new(uint64_t handle, size_t limit, size_t ok_off, size_t err_off,
                               TepAsyncFuture *out_fut) {
    TepAsyncIoTlsReadState *s = (TepAsyncIoTlsReadState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tls read allocation failed");
    s->obj = tep_async_tls_acquire(handle, 1);
    s->limit = limit;
    s->ok_off = ok_off;
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tls_read_vtable;
}

typedef struct TepAsyncIoTlsWriteState {
    TepAsyncTlsObj *obj;
    unsigned char *buf;
    size_t len;
    size_t sent;
    int pending_chunk;
    int init_err;
    size_t err_off;
} TepAsyncIoTlsWriteState;

static void tep_async_io_tls_write_drop(void *raw) {
    TepAsyncIoTlsWriteState *s = (TepAsyncIoTlsWriteState *)raw;
    tep_async_tls_obj_release(s->obj);
    free(s->buf);
    free(s);
}

static uint8_t tep_async_io_tls_write_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTlsWriteState *s = (TepAsyncIoTlsWriteState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    if (!s->obj) {
        tep_async_io_write_err(out, s->err_off, EBADF);
        return 1;
    }
    while (s->sent < s->len) {
        if (s->pending_chunk == 0) {
            size_t rem = s->len - s->sent;
            s->pending_chunk = rem > (size_t)INT_MAX ? INT_MAX : (int)rem;
        }
        pthread_mutex_lock(&s->obj->mu);
        if (s->obj->closed || s->obj->fd < 0) {
            pthread_mutex_unlock(&s->obj->mu);
            tep_async_io_write_err(out, s->err_off, EBADF);
            return 1;
        }
        int fd = s->obj->fd;
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int k = tls_api.SSL_write(s->obj->ssl, s->buf + s->sent, s->pending_chunk);
        int saved = errno;
        tls_sigpipe_unblock(&g);
        if (k > 0) {
            pthread_mutex_unlock(&s->obj->mu);
            s->sent += (size_t)k;
            s->pending_chunk = 0;
            continue;
        }
        int e = tep_async_tls_err(s->obj->ssl, k, saved, 0);
        pthread_mutex_unlock(&s->obj->mu);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            uint32_t ev = (e == -TEP_SSL_ERROR_WANT_READ) ? EPOLLIN : EPOLLOUT;
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, fd, ev, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tls_api.ERR_clear_error();
        tep_async_io_write_err(out, s->err_off, e ? e : EPIPE);
        return 1;
    }
    tep_async_io_write_ok_unit(out);
    return 1;
}

static const void *const tep_async_io_tls_write_vtable[2] = {
    (const void *)tep_async_io_tls_write_drop,
    (const void *)tep_async_io_tls_write_poll,
};

void tep_rt_async_tls_write_all_new(uint64_t handle, const unsigned char *data, size_t len,
                                    size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTlsWriteState *s = (TepAsyncIoTlsWriteState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tls write allocation failed");
    s->obj = tep_async_tls_acquire(handle, 1);
    s->len = len;
    s->err_off = err_off;
    s->init_err = tep_async_io_dup_bytes(data, len, &s->buf);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tls_write_vtable;
}

typedef struct TepAsyncIoTlsShutdownState {
    TepAsyncTlsObj *obj;
    size_t err_off;
} TepAsyncIoTlsShutdownState;

static void tep_async_io_tls_shutdown_drop(void *raw) {
    TepAsyncIoTlsShutdownState *s = (TepAsyncIoTlsShutdownState *)raw;
    tep_async_tls_obj_release(s->obj);
    free(s);
}

static uint8_t tep_async_io_tls_shutdown_poll(void *raw, void *cx, void *out) {
    TepAsyncIoTlsShutdownState *s = (TepAsyncIoTlsShutdownState *)raw;
    if (!s->obj) {
        tep_async_io_write_err(out, s->err_off, EBADF);
        return 1;
    }
    for (;;) {
        pthread_mutex_lock(&s->obj->mu);
        if (s->obj->closed || s->obj->fd < 0) {
            pthread_mutex_unlock(&s->obj->mu);
            tep_async_io_write_err(out, s->err_off, EBADF);
            return 1;
        }
        int fd = s->obj->fd;
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int rc = tls_api.SSL_shutdown(s->obj->ssl);
        int saved = errno;
        tls_sigpipe_unblock(&g);
        if (rc == 0 || rc == 1) {
            pthread_mutex_unlock(&s->obj->mu);
            tep_async_io_write_ok_unit(out);
            return 1;
        }
        int e = tep_async_tls_err(s->obj->ssl, rc, saved, 1);
        pthread_mutex_unlock(&s->obj->mu);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            uint32_t ev = (e == -TEP_SSL_ERROR_WANT_READ) ? EPOLLIN : EPOLLOUT;
            uint64_t ready = 0;
            int wrc = tep_rt_async_reactor_wait_fd(cx, fd, ev, &ready);
            if (wrc == 1) continue;
            if (wrc == 0) return 0;
            tep_async_io_write_err(out, s->err_off, errno ? errno : EIO);
            return 1;
        }
        tls_api.ERR_clear_error();
        if (e == EPIPE || e == ECONNRESET || e == 0) {
            tep_async_io_write_ok_unit(out);
        } else {
            tep_async_io_write_err(out, s->err_off, e);
        }
        return 1;
    }
}

static const void *const tep_async_io_tls_shutdown_vtable[2] = {
    (const void *)tep_async_io_tls_shutdown_drop,
    (const void *)tep_async_io_tls_shutdown_poll,
};

void tep_rt_async_tls_shutdown_new(uint64_t handle, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoTlsShutdownState *s = (TepAsyncIoTlsShutdownState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async tls shutdown allocation failed");
    s->obj = tep_async_tls_acquire(handle, 1);
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_tls_shutdown_vtable;
}

// ---------------------------------------------------------------------------
#endif
// Blocking-pool Async Filesystem (ref-counted, cancellation-safe)
// ---------------------------------------------------------------------------

enum {
    TEP_AIO_FS_READ_BYTES = 1,
    TEP_AIO_FS_WRITE_BYTES = 2,
    TEP_AIO_FS_READ_TEXT = 3,
    TEP_AIO_FS_WRITE_TEXT = 4,
    TEP_AIO_FS_OPEN = 5,
    TEP_AIO_FS_READ = 6,
    TEP_AIO_FS_WRITE = 7,
    TEP_AIO_FS_FLUSH = 8,
    TEP_AIO_FS_CLOSE = 9,
};

typedef struct TepAsyncIoFsShared {
    _Atomic size_t refs;
    _Atomic int done;
    int op;
    unsigned char *path;
    size_t path_len;
    unsigned char *in_buf;
    size_t in_len;
    uint32_t opts;
    uint64_t fd;
    size_t limit;
    int err;
    int transferred;
    uint64_t out_u64;
    size_t out_usize;
    TepBuffer out_buf;
} TepAsyncIoFsShared;

static void tep_async_io_fs_shared_release(TepAsyncIoFsShared *sh) {
    if (!sh) return;
    if (atomic_fetch_sub_explicit(&sh->refs, 1, memory_order_acq_rel) != 1) return;
    // The last worker or future closes its operation descriptor, including
    // an explicit close future cancelled before its first poll.
    if (sh->fd != TEP_CLOSED_FD) (void)tep_rt_close(sh->fd);
    // Close newly opened fd if the future was cancelled before claiming it.
    if (sh->op == TEP_AIO_FS_OPEN && !sh->err && !sh->transferred &&
        atomic_load_explicit(&sh->done, memory_order_relaxed)) {
        (void)tep_rt_close(sh->out_u64);
    }
    tep_rt_free(sh->out_buf.data);
    free(sh->in_buf);
    free(sh->path);
    free(sh);
}

static void tep_async_io_fs_work(void *arg) {
    TepAsyncIoFsShared *sh = (TepAsyncIoFsShared *)arg;
    switch (sh->op) {
        case TEP_AIO_FS_READ_BYTES:
            sh->err = tep_rt_read_bytes(sh->path, sh->path_len, &sh->out_buf);
            break;
        case TEP_AIO_FS_WRITE_BYTES:
        case TEP_AIO_FS_WRITE_TEXT:
            sh->err = tep_rt_write_file(sh->path, sh->path_len, sh->in_buf, sh->in_len);
            break;
        case TEP_AIO_FS_READ_TEXT:
            sh->err = tep_rt_read_text(sh->path, sh->path_len, &sh->out_buf);
            break;
        case TEP_AIO_FS_OPEN:
            sh->err = tep_rt_open_opts(sh->path, sh->path_len, sh->opts, &sh->out_u64);
            break;
        case TEP_AIO_FS_READ:
            sh->err = tep_rt_read_chunk(sh->fd, sh->limit, &sh->out_buf);
            break;
        case TEP_AIO_FS_WRITE:
            sh->err = tep_rt_write_chunk(sh->fd, sh->in_buf, sh->in_len, &sh->out_usize);
            break;
        case TEP_AIO_FS_FLUSH:
            sh->err = tep_rt_sync_all(sh->fd);
            break;
        case TEP_AIO_FS_CLOSE:
            sh->err = tep_rt_close(sh->fd);
            sh->fd = TEP_CLOSED_FD;
            break;
        default:
            sh->err = EINVAL;
            break;
    }
    atomic_store_explicit(&sh->done, 1, memory_order_release);
}

static void tep_async_io_fs_cleanup(void *arg) {
    tep_async_io_fs_shared_release((TepAsyncIoFsShared *)arg);
}

typedef struct TepAsyncIoFsState {
    TepAsyncIoFsShared *sh;
    int submitted;
    int init_err;
    size_t ok_off;
    size_t err_off;
} TepAsyncIoFsState;

static void tep_async_io_fs_drop(void *raw) {
    TepAsyncIoFsState *s = (TepAsyncIoFsState *)raw;
    tep_async_io_fs_shared_release(s->sh);
    free(s);
}

static uint8_t tep_async_io_fs_poll(void *raw, void *cx, void *out) {
    TepAsyncIoFsState *s = (TepAsyncIoFsState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    TepAsyncIoFsShared *sh = s->sh;
    if (!s->submitted) {
        s->submitted = 1;
        atomic_fetch_add_explicit(&sh->refs, 1, memory_order_relaxed);
        void *wk = tep_rt_async_cx_waker(cx);
        if (tep_rt_async_submit_blocking(tep_async_io_fs_work, sh,
                                         tep_async_io_fs_cleanup, wk) != 0) {
            int saved = errno ? errno : EIO;
            tep_async_io_write_err(out, s->err_off, saved);
            return 1;
        }
    }
    if (!atomic_load_explicit(&sh->done, memory_order_acquire)) return 0;
    if (sh->err) {
        tep_async_io_write_err(out, s->err_off, sh->err);
        return 1;
    }
    sh->transferred = 1;
    switch (sh->op) {
        case TEP_AIO_FS_READ_BYTES:
        case TEP_AIO_FS_READ_TEXT:
        case TEP_AIO_FS_READ:
            tep_async_io_write_ok_buf(out, s->ok_off, &sh->out_buf);
            break;
        case TEP_AIO_FS_OPEN:
            tep_async_io_write_ok_u64(out, s->ok_off, sh->out_u64);
            break;
        case TEP_AIO_FS_WRITE:
            tep_async_io_write_ok_usize(out, s->ok_off, sh->out_usize);
            break;
        default:
            tep_async_io_write_ok_unit(out);
            break;
    }
    return 1;
}

static const void *const tep_async_io_fs_vtable[2] = {
    (const void *)tep_async_io_fs_drop,
    (const void *)tep_async_io_fs_poll,
};

static TepAsyncIoFsState *tep_async_io_fs_make(int op, size_t ok_off, size_t err_off) {
    TepAsyncIoFsState *s = (TepAsyncIoFsState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async fs allocation failed");
    TepAsyncIoFsShared *sh = (TepAsyncIoFsShared *)calloc(1, sizeof(*sh));
    if (!sh) tep_async_panic("async fs shared allocation failed");
    atomic_init(&sh->refs, 1);
    atomic_init(&sh->done, 0);
    sh->op = op;
    sh->fd = TEP_CLOSED_FD;
    tep_rt_buffer(&sh->out_buf, 0, 1);
    s->sh = sh;
    s->ok_off = ok_off;
    s->err_off = err_off;
    return s;
}

void tep_rt_async_fs_read_bytes_new(const unsigned char *path, size_t path_len,
                                    size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_READ_BYTES, ok_off, err_off);
    s->sh->path_len = path_len;
    s->init_err = tep_async_io_dup_bytes(path, path_len, &s->sh->path);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_write_bytes_new(const unsigned char *path, size_t path_len,
                                     const unsigned char *data, size_t data_len,
                                     size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_WRITE_BYTES, 0, err_off);
    s->sh->path_len = path_len;
    s->sh->in_len = data_len;
    s->init_err = tep_async_io_dup_bytes(path, path_len, &s->sh->path);
    if (!s->init_err) s->init_err = tep_async_io_dup_bytes(data, data_len, &s->sh->in_buf);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_read_text_new(const unsigned char *path, size_t path_len,
                                   size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_READ_TEXT, ok_off, err_off);
    s->sh->path_len = path_len;
    s->init_err = tep_async_io_dup_bytes(path, path_len, &s->sh->path);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_write_text_new(const unsigned char *path, size_t path_len,
                                    const unsigned char *text, size_t text_len,
                                    size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_WRITE_TEXT, 0, err_off);
    s->sh->path_len = path_len;
    s->sh->in_len = text_len;
    s->init_err = tep_async_io_dup_bytes(path, path_len, &s->sh->path);
    if (!s->init_err) s->init_err = tep_async_io_dup_bytes(text, text_len, &s->sh->in_buf);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_open_new(const unsigned char *path, size_t path_len, uint32_t opts,
                              size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_OPEN, ok_off, err_off);
    s->sh->path_len = path_len;
    s->sh->opts = opts;
    s->init_err = tep_async_io_dup_bytes(path, path_len, &s->sh->path);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_read_new(uint64_t fd, size_t limit,
                              size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_READ, ok_off, err_off);
    s->init_err = tep_async_io_dup_fd(fd, &s->sh->fd);
    s->sh->limit = limit;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_write_new(uint64_t fd, const unsigned char *data, size_t data_len,
                               size_t ok_off, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_WRITE, ok_off, err_off);
    s->init_err = tep_async_io_dup_fd(fd, &s->sh->fd);
    s->sh->in_len = data_len;
    if (!s->init_err) s->init_err = tep_async_io_dup_bytes(data, data_len, &s->sh->in_buf);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_flush_new(uint64_t fd, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_FLUSH, 0, err_off);
    s->init_err = tep_async_io_dup_fd(fd, &s->sh->fd);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

void tep_rt_async_fs_close_new(uint64_t fd, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoFsState *s = tep_async_io_fs_make(TEP_AIO_FS_CLOSE, 0, err_off);
    s->sh->fd = fd;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_fs_vtable;
}

// ---------------------------------------------------------------------------
// Blocking-pool Async Process (ref-counted, cancellation-safe)
// ---------------------------------------------------------------------------

enum {
    TEP_AIO_PROC_SPAWN = 1,
    TEP_AIO_PROC_OUTPUT = 2,
    TEP_AIO_PROC_STATUS = 3,
    TEP_AIO_PROC_WAIT = 4,
};

typedef struct TepAsyncIoProcShared {
    _Atomic size_t refs;
    _Atomic int done;
    int op;
    unsigned char *program;
    size_t program_len;
    TepBuffer *args;
    size_t args_count;
    unsigned char *dir;
    size_t dir_len;
    uint32_t clear_env;
    TepBuffer *removed;
    size_t rem_count;
    TepBuffer *set_env;
    size_t set_count;
    uint32_t stdin_mode;
    unsigned char *stdin_data;
    size_t stdin_len;
    size_t max_bytes;
    uint64_t timeout_ms;
    uint64_t pid;
    int err;
    int transferred;
    uint64_t out_u64;
    TepOutput out_output;
} TepAsyncIoProcShared;

static void tep_async_io_proc_shared_release(TepAsyncIoProcShared *sh) {
    if (!sh) return;
    if (atomic_fetch_sub_explicit(&sh->refs, 1, memory_order_acq_rel) != 1) return;
    // Reap newly spawned child if future was dropped/cancelled before claiming it.
    if (sh->op == TEP_AIO_PROC_SPAWN && !sh->err && !sh->transferred &&
        atomic_load_explicit(&sh->done, memory_order_relaxed)) {
        (void)tep_rt_async_process_reap(sh->out_u64);
    }
    tep_rt_free(sh->out_output.out.data);
    tep_rt_free(sh->out_output.err.data);
    free(sh->stdin_data);
    tep_async_io_free_buf_list(sh->set_env, sh->set_count);
    tep_async_io_free_buf_list(sh->removed, sh->rem_count);
    free(sh->dir);
    tep_async_io_free_buf_list(sh->args, sh->args_count);
    free(sh->program);
    free(sh);
}

static void tep_async_io_proc_work(void *arg) {
    TepAsyncIoProcShared *sh = (TepAsyncIoProcShared *)arg;
    switch (sh->op) {
        case TEP_AIO_PROC_SPAWN:
            sh->err = tep_rt_process_spawn(
                sh->program, sh->program_len, sh->args, sh->args_count,
                sh->dir, sh->dir_len, sh->clear_env,
                sh->removed, sh->rem_count, sh->set_env, sh->set_count,
                sh->stdin_mode, sh->stdin_data, sh->stdin_len, &sh->out_u64);
            break;
        case TEP_AIO_PROC_OUTPUT:
            sh->err = tep_rt_process_output_ex(
                sh->program, sh->program_len, sh->args, sh->args_count,
                sh->dir, sh->dir_len, sh->clear_env,
                sh->removed, sh->rem_count, sh->set_env, sh->set_count,
                sh->stdin_mode, sh->stdin_data, sh->stdin_len,
                sh->max_bytes, sh->timeout_ms, &sh->out_output);
            break;
        case TEP_AIO_PROC_STATUS:
            sh->err = tep_rt_process_status_ex(
                sh->program, sh->program_len, sh->args, sh->args_count,
                sh->dir, sh->dir_len, sh->clear_env,
                sh->removed, sh->rem_count, sh->set_env, sh->set_count,
                sh->stdin_mode, sh->stdin_data, sh->stdin_len,
                sh->timeout_ms, &sh->out_u64);
            break;
        case TEP_AIO_PROC_WAIT:
            sh->err = tep_rt_child_wait(sh->pid, &sh->out_u64);
            break;
        default:
            sh->err = EINVAL;
            break;
    }
    atomic_store_explicit(&sh->done, 1, memory_order_release);
}

static void tep_async_io_proc_cleanup(void *arg) {
    tep_async_io_proc_shared_release((TepAsyncIoProcShared *)arg);
}

typedef struct TepAsyncIoProcState {
    TepAsyncIoProcShared *sh;
    int submitted;
    int init_err;
    size_t out_size;
    size_t ok_off;
    size_t ok_stdout_off;
    size_t ok_stderr_off;
    size_t err_off;
} TepAsyncIoProcState;

static void tep_async_io_proc_drop(void *raw) {
    TepAsyncIoProcState *s = (TepAsyncIoProcState *)raw;
    tep_async_io_proc_shared_release(s->sh);
    free(s);
}

static uint8_t tep_async_io_proc_poll(void *raw, void *cx, void *out) {
    TepAsyncIoProcState *s = (TepAsyncIoProcState *)raw;
    if (s->init_err) {
        tep_async_io_write_err(out, s->err_off, s->init_err);
        return 1;
    }
    TepAsyncIoProcShared *sh = s->sh;
    if (!s->submitted) {
        s->submitted = 1;
        atomic_fetch_add_explicit(&sh->refs, 1, memory_order_relaxed);
        void *wk = tep_rt_async_cx_waker(cx);
        if (tep_rt_async_submit_blocking(tep_async_io_proc_work, sh,
                                         tep_async_io_proc_cleanup, wk) != 0) {
            int saved = errno ? errno : EIO;
            tep_async_io_write_err(out, s->err_off, saved);
            return 1;
        }
    }
    if (!atomic_load_explicit(&sh->done, memory_order_acquire)) return 0;
    if (sh->err) {
        tep_async_io_write_err(out, s->err_off, sh->err);
        return 1;
    }
    sh->transferred = 1;
    if (sh->op == TEP_AIO_PROC_SPAWN) {
        if (out) {
            unsigned char *dst = (unsigned char *)out;
            if (s->out_size) memset(dst, 0, s->out_size);
            dst[0] = 0;
            memcpy(dst + s->ok_off, &sh->out_u64, sizeof(sh->out_u64));
        }
    } else if (sh->op == TEP_AIO_PROC_OUTPUT) {
        if (out) {
            unsigned char *dst = (unsigned char *)out;
            dst[0] = 0;
            memcpy(dst + s->ok_off, &sh->out_output.status, sizeof(sh->out_output.status));
            memcpy(dst + s->ok_stdout_off, &sh->out_output.out, sizeof(sh->out_output.out));
            memcpy(dst + s->ok_stderr_off, &sh->out_output.err, sizeof(sh->out_output.err));
            tep_rt_buffer(&sh->out_output.out, 0, 1);
            tep_rt_buffer(&sh->out_output.err, 0, 1);
        } else {
            tep_rt_free(sh->out_output.out.data);
            tep_rt_free(sh->out_output.err.data);
            tep_rt_buffer(&sh->out_output.out, 0, 1);
            tep_rt_buffer(&sh->out_output.err, 0, 1);
        }
    } else {
        tep_async_io_write_ok_u64(out, s->ok_off, sh->out_u64);
    }
    return 1;
}

static const void *const tep_async_io_proc_vtable[2] = {
    (const void *)tep_async_io_proc_drop,
    (const void *)tep_async_io_proc_poll,
};

static TepAsyncIoProcState *tep_async_io_proc_make(
    int op,
    const unsigned char *program, size_t program_len,
    const TepBuffer *args, size_t args_count,
    const unsigned char *dir, size_t dir_len,
    uint32_t clear_env,
    const TepBuffer *removed, size_t rem_count,
    const TepBuffer *set_env, size_t set_count,
    uint32_t stdin_mode,
    const unsigned char *stdin_data, size_t stdin_len,
    size_t out_size, size_t ok_off, size_t ok_stdout_off, size_t ok_stderr_off,
    size_t err_off) {
    TepAsyncIoProcState *s = (TepAsyncIoProcState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async process allocation failed");
    TepAsyncIoProcShared *sh = (TepAsyncIoProcShared *)calloc(1, sizeof(*sh));
    if (!sh) tep_async_panic("async process shared allocation failed");
    atomic_init(&sh->refs, 1);
    atomic_init(&sh->done, 0);
    sh->op = op;
    sh->clear_env = clear_env;
    sh->stdin_mode = stdin_mode;
    sh->program_len = program_len;
    sh->dir_len = dir_len;
    sh->stdin_len = stdin_len;
    tep_rt_buffer(&sh->out_output.out, 0, 1);
    tep_rt_buffer(&sh->out_output.err, 0, 1);
    s->sh = sh;
    s->out_size = out_size;
    s->ok_off = ok_off;
    s->ok_stdout_off = ok_stdout_off;
    s->ok_stderr_off = ok_stderr_off;
    s->err_off = err_off;
    int err = tep_async_io_dup_bytes(program, program_len, &sh->program);
    if (!err) err = tep_async_io_dup_buf_list(args, args_count, &sh->args, &sh->args_count);
    if (!err) err = tep_async_io_dup_bytes(dir, dir_len, &sh->dir);
    if (!err) err = tep_async_io_dup_buf_list(removed, rem_count, &sh->removed, &sh->rem_count);
    if (!err) err = tep_async_io_dup_buf_list(set_env, set_count, &sh->set_env, &sh->set_count);
    if (!err) err = tep_async_io_dup_bytes(stdin_data, stdin_len, &sh->stdin_data);
    s->init_err = err;
    return s;
}

void tep_rt_async_process_spawn_new(
    const unsigned char *program, size_t program_len,
    const TepBuffer *args, size_t args_count,
    const unsigned char *dir, size_t dir_len,
    uint32_t clear_env,
    const TepBuffer *removed, size_t rem_count,
    const TepBuffer *set_env, size_t set_count,
    uint32_t stdin_mode,
    const unsigned char *stdin_data, size_t stdin_len,
    size_t out_size, size_t ok_pid_off, size_t err_off,
    TepAsyncFuture *out_fut) {
    TepAsyncIoProcState *s = tep_async_io_proc_make(
        TEP_AIO_PROC_SPAWN, program, program_len, args, args_count,
        dir, dir_len, clear_env, removed, rem_count, set_env, set_count,
        stdin_mode, stdin_data, stdin_len, out_size, ok_pid_off, 0, 0, err_off);
    out_fut->state = s;
    out_fut->vtable = tep_async_io_proc_vtable;
}

void tep_rt_async_process_output_new(
    const unsigned char *program, size_t program_len,
    const TepBuffer *args, size_t args_count,
    const unsigned char *dir, size_t dir_len,
    uint32_t clear_env,
    const TepBuffer *removed, size_t rem_count,
    const TepBuffer *set_env, size_t set_count,
    uint32_t stdin_mode,
    const unsigned char *stdin_data, size_t stdin_len,
    size_t max_bytes, uint64_t timeout_ms,
    size_t ok_status_off, size_t ok_stdout_off, size_t ok_stderr_off, size_t err_off,
    TepAsyncFuture *out_fut) {
    TepAsyncIoProcState *s = tep_async_io_proc_make(
        TEP_AIO_PROC_OUTPUT, program, program_len, args, args_count,
        dir, dir_len, clear_env, removed, rem_count, set_env, set_count,
        stdin_mode, stdin_data, stdin_len, 0, ok_status_off, ok_stdout_off, ok_stderr_off, err_off);
    s->sh->max_bytes = max_bytes;
    s->sh->timeout_ms = timeout_ms;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_proc_vtable;
}

void tep_rt_async_process_status_new(
    const unsigned char *program, size_t program_len,
    const TepBuffer *args, size_t args_count,
    const unsigned char *dir, size_t dir_len,
    uint32_t clear_env,
    const TepBuffer *removed, size_t rem_count,
    const TepBuffer *set_env, size_t set_count,
    uint32_t stdin_mode,
    const unsigned char *stdin_data, size_t stdin_len,
    uint64_t timeout_ms,
    size_t ok_off, size_t err_off,
    TepAsyncFuture *out_fut) {
    TepAsyncIoProcState *s = tep_async_io_proc_make(
        TEP_AIO_PROC_STATUS, program, program_len, args, args_count,
        dir, dir_len, clear_env, removed, rem_count, set_env, set_count,
        stdin_mode, stdin_data, stdin_len, 0, ok_off, 0, 0, err_off);
    s->sh->timeout_ms = timeout_ms;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_proc_vtable;
}

void tep_rt_async_process_wait_new(uint64_t pid, size_t ok_off, size_t err_off,
                                   TepAsyncFuture *out_fut) {
    TepAsyncIoProcState *s = tep_async_io_proc_make(
        TEP_AIO_PROC_WAIT, NULL, 0, NULL, 0, NULL, 0, 0, NULL, 0, NULL, 0, 0, NULL, 0,
        0, ok_off, 0, 0, err_off);
    s->sh->pid = pid;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_proc_vtable;
}

typedef struct TepAsyncIoProcKillState {
    uint64_t pid;
    size_t err_off;
} TepAsyncIoProcKillState;

static void tep_async_io_proc_kill_drop(void *raw) {
    free(raw);
}

static uint8_t tep_async_io_proc_kill_poll(void *raw, void *cx, void *out) {
    (void)cx;
    TepAsyncIoProcKillState *s = (TepAsyncIoProcKillState *)raw;
    int err = tep_rt_child_kill(s->pid);
    if (err) {
        tep_async_io_write_err(out, s->err_off, err);
    } else {
        tep_async_io_write_ok_unit(out);
    }
    return 1;
}

static const void *const tep_async_io_proc_kill_vtable[2] = {
    (const void *)tep_async_io_proc_kill_drop,
    (const void *)tep_async_io_proc_kill_poll,
};

void tep_rt_async_process_kill_new(uint64_t pid, size_t err_off, TepAsyncFuture *out_fut) {
    TepAsyncIoProcKillState *s = (TepAsyncIoProcKillState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async process kill allocation failed");
    s->pid = pid;
    s->err_off = err_off;
    out_fut->state = s;
    out_fut->vtable = tep_async_io_proc_kill_vtable;
}

#endif
