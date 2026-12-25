// Lazy OpenSSL TLS 1.2+ support loaded via dlopen/dlsym (no -lssl/-lcrypto link).
// Never calls dlclose so ASan/LSan symbolization remains intact.
// Client contexts always enforce SSL_VERIFY_PEER with hostname or IP checks.
#include <dlfcn.h>
#include <pthread.h>
#include <signal.h>

// Constants verified against OpenSSL 4.1.1 headers (ssl.h, prov_ssl.h, tls1.h, x509.h, x509_vfy.h).
#define TEP_SSL_VERIFY_PEER 0x01
#define TEP_SSL_CTRL_MODE 33
#define TEP_SSL_MODE_AUTO_RETRY 0x00000004L
#define TEP_SSL_CTRL_SET_TLSEXT_HOSTNAME 55
#define TEP_TLSEXT_NAMETYPE_host_name 0L
#define TEP_SSL_CTRL_SET_MIN_PROTO_VERSION 123
#define TEP_TLS1_2_VERSION 0x0303L
#define TEP_X509_FILETYPE_PEM 1
#define TEP_X509_V_OK 0L
#define TEP_SSL_ERROR_NONE 0
#define TEP_SSL_ERROR_SSL 1
#define TEP_SSL_ERROR_WANT_READ 2
#define TEP_SSL_ERROR_WANT_WRITE 3
#define TEP_SSL_ERROR_SYSCALL 5
#define TEP_SSL_ERROR_ZERO_RETURN 6

typedef struct ssl_method_st TepSslMethod;
typedef struct ssl_ctx_st TepSslCtx;
typedef struct ssl_st TepSsl;
typedef struct x509_verify_param_st TepX509VerifyParam;

typedef struct {
    const TepSslMethod *(*TLS_client_method)(void);
    const TepSslMethod *(*TLS_server_method)(void);
    TepSslCtx *(*SSL_CTX_new)(const TepSslMethod *);
    void (*SSL_CTX_free)(TepSslCtx *);
    void (*SSL_CTX_set_verify)(TepSslCtx *, int, int (*)(int, void *));
    int (*SSL_CTX_set_default_verify_paths)(TepSslCtx *);
    int (*SSL_CTX_load_verify_locations)(TepSslCtx *, const char *, const char *);
    int (*SSL_CTX_use_certificate_chain_file)(TepSslCtx *, const char *);
    int (*SSL_CTX_use_PrivateKey_file)(TepSslCtx *, const char *, int);
    int (*SSL_CTX_check_private_key)(const TepSslCtx *);
    long (*SSL_CTX_ctrl)(TepSslCtx *, int, long, void *);
    TepSsl *(*SSL_new)(TepSslCtx *);
    void (*SSL_free)(TepSsl *);
    int (*SSL_set_fd)(TepSsl *, int);
    long (*SSL_ctrl)(TepSsl *, int, long, void *);
    TepX509VerifyParam *(*SSL_get0_param)(TepSsl *);
    long (*SSL_get_verify_result)(const TepSsl *);
    int (*SSL_connect)(TepSsl *);
    int (*SSL_accept)(TepSsl *);
    int (*SSL_read)(TepSsl *, void *, int);
    int (*SSL_write)(TepSsl *, const void *, int);
    int (*SSL_shutdown)(TepSsl *);
    int (*SSL_get_error)(const TepSsl *, int);
    int (*X509_VERIFY_PARAM_set1_host)(TepX509VerifyParam *, const char *, size_t);
    int (*X509_VERIFY_PARAM_set1_ip_asc)(TepX509VerifyParam *, const char *);
    void (*ERR_clear_error)(void);
} TepTlsApi;

typedef struct {
    uint64_t id;
    int kind; // 0 = free, 1 = stream, 2 = acceptor
    int fd;
    TepSsl *ssl;
    TepSslCtx *ctx;
    uint64_t timeout_ms;
} TepTlsSlot;

static pthread_mutex_t tls_lock = PTHREAD_MUTEX_INITIALIZER;
static int tls_init_state = 0; // 0 = uninit, 1 = ready, -1 = unavailable
static void *tls_lib_ssl = NULL;
static void *tls_lib_crypto = NULL;
static TepTlsApi tls_api;
static TepTlsSlot *tls_slots = NULL;
static size_t tls_slot_cap = 0;
static size_t tls_live_count = 0;
static uint64_t tls_next_id = 1;

static int tls_load_sym(void *lib, const char *name, void *out_fn) {
    void *sym = dlsym(lib, name);
    if (!sym) return 0;
    memcpy(out_fn, &sym, sizeof sym);
    return 1;
}

static void *tls_dlopen_first(const char *const *names, size_t count) {
    for (size_t i = 0; i < count; ++i) {
        void *h = dlopen(names[i], RTLD_NOW | RTLD_LOCAL);
        if (h) return h;
    }
    return NULL;
}

static int tls_ensure_init(void) {
    pthread_mutex_lock(&tls_lock);
    if (tls_init_state != 0) {
        int ok = tls_init_state == 1;
        pthread_mutex_unlock(&tls_lock);
        return ok ? 0 : ENOSYS;
    }
#ifdef __APPLE__
    static const char *const ssl_names[] = {"libssl.4.dylib", "libssl.3.dylib", "libssl.dylib"};
    static const char *const crypto_names[] = {"libcrypto.4.dylib", "libcrypto.3.dylib", "libcrypto.dylib"};
#else
    static const char *const ssl_names[] = {"libssl.so.4", "libssl.so.3", "libssl.so"};
    static const char *const crypto_names[] = {"libcrypto.so.4", "libcrypto.so.3", "libcrypto.so"};
#endif
    tls_lib_crypto = tls_dlopen_first(crypto_names, 3);
    tls_lib_ssl = tls_dlopen_first(ssl_names, 3);
    if (!tls_lib_ssl || !tls_lib_crypto) {
        tls_init_state = -1;
        pthread_mutex_unlock(&tls_lock);
        return ENOSYS;
    }
    TepTlsApi a;
    memset(&a, 0, sizeof a);
    int ok = 1;
    ok &= tls_load_sym(tls_lib_ssl, "TLS_client_method", &a.TLS_client_method);
    ok &= tls_load_sym(tls_lib_ssl, "TLS_server_method", &a.TLS_server_method);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_new", &a.SSL_CTX_new);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_free", &a.SSL_CTX_free);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_set_verify", &a.SSL_CTX_set_verify);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_set_default_verify_paths", &a.SSL_CTX_set_default_verify_paths);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_load_verify_locations", &a.SSL_CTX_load_verify_locations);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_use_certificate_chain_file", &a.SSL_CTX_use_certificate_chain_file);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_use_PrivateKey_file", &a.SSL_CTX_use_PrivateKey_file);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_check_private_key", &a.SSL_CTX_check_private_key);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_CTX_ctrl", &a.SSL_CTX_ctrl);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_new", &a.SSL_new);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_free", &a.SSL_free);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_set_fd", &a.SSL_set_fd);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_ctrl", &a.SSL_ctrl);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_get0_param", &a.SSL_get0_param);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_get_verify_result", &a.SSL_get_verify_result);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_connect", &a.SSL_connect);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_accept", &a.SSL_accept);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_read", &a.SSL_read);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_write", &a.SSL_write);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_shutdown", &a.SSL_shutdown);
    ok &= tls_load_sym(tls_lib_ssl, "SSL_get_error", &a.SSL_get_error);
    ok &= tls_load_sym(tls_lib_crypto, "X509_VERIFY_PARAM_set1_host", &a.X509_VERIFY_PARAM_set1_host);
    ok &= tls_load_sym(tls_lib_crypto, "X509_VERIFY_PARAM_set1_ip_asc", &a.X509_VERIFY_PARAM_set1_ip_asc);
    ok &= tls_load_sym(tls_lib_crypto, "ERR_clear_error", &a.ERR_clear_error);
    if (!ok) {
        tls_init_state = -1;
        pthread_mutex_unlock(&tls_lock);
        return ENOSYS;
    }
    tls_api = a;
    tls_init_state = 1;
    pthread_mutex_unlock(&tls_lock);
    return 0;
}

static int tls_insert_slot(int kind, int fd, TepSsl *ssl, TepSslCtx *ctx,
                           uint64_t timeout_ms, uint64_t *out_id) {
    pthread_mutex_lock(&tls_lock);
    size_t idx = tls_slot_cap;
    for (size_t i = 0; i < tls_slot_cap; ++i) {
        if (tls_slots[i].kind == 0) { idx = i; break; }
    }
    if (idx == tls_slot_cap) {
        size_t next_cap = tls_slot_cap ? tls_slot_cap * 2 : 16;
        if (next_cap <= tls_slot_cap || next_cap > SIZE_MAX / sizeof(TepTlsSlot)) {
            pthread_mutex_unlock(&tls_lock);
            return ENOMEM;
        }
        TepTlsSlot *grown = realloc(tls_slots, next_cap * sizeof(TepTlsSlot));
        if (!grown) {
            pthread_mutex_unlock(&tls_lock);
            return ENOMEM;
        }
        for (size_t i = tls_slot_cap; i < next_cap; ++i) {
            grown[i] = (TepTlsSlot){0};
        }
        tls_slots = grown;
        tls_slot_cap = next_cap;
    }
    uint64_t id = tls_next_id++;
    if (tls_next_id == 0 || tls_next_id == TEP_CLOSED_FD) tls_next_id = 1;
    tls_slots[idx] = (TepTlsSlot){
        .id = id,
        .kind = kind,
        .fd = fd,
        .ssl = ssl,
        .ctx = ctx,
        .timeout_ms = timeout_ms,
    };
    ++tls_live_count;
    *out_id = id;
    pthread_mutex_unlock(&tls_lock);
    return 0;
}

static int tls_lookup_slot(uint64_t id, int expected_kind, TepTlsSlot *out) {
    if (!id || id == TEP_CLOSED_FD) return EBADF;
    pthread_mutex_lock(&tls_lock);
    for (size_t i = 0; i < tls_slot_cap; ++i) {
        if (tls_slots[i].kind == expected_kind && tls_slots[i].id == id) {
            *out = tls_slots[i];
            pthread_mutex_unlock(&tls_lock);
            return 0;
        }
    }
    pthread_mutex_unlock(&tls_lock);
    return EBADF;
}

static int tls_set_slot_timeout(uint64_t id, uint64_t ms) {
    if (!id || id == TEP_CLOSED_FD) return EBADF;
    pthread_mutex_lock(&tls_lock);
    for (size_t i = 0; i < tls_slot_cap; ++i) {
        if (tls_slots[i].kind != 0 && tls_slots[i].id == id) {
            tls_slots[i].timeout_ms = ms;
            pthread_mutex_unlock(&tls_lock);
            return 0;
        }
    }
    pthread_mutex_unlock(&tls_lock);
    return EBADF;
}

static int tls_take_slot(uint64_t id, TepTlsSlot *out) {
    if (!id || id == TEP_CLOSED_FD) return 0;
    pthread_mutex_lock(&tls_lock);
    for (size_t i = 0; i < tls_slot_cap; ++i) {
        if (tls_slots[i].kind != 0 && tls_slots[i].id == id) {
            *out = tls_slots[i];
            tls_slots[i] = (TepTlsSlot){0};
            if (tls_live_count) --tls_live_count;
            if (!tls_live_count) {
                free(tls_slots);
                tls_slots = NULL;
                tls_slot_cap = 0;
            }
            pthread_mutex_unlock(&tls_lock);
            return 1;
        }
    }
    pthread_mutex_unlock(&tls_lock);
    return 0;
}

static void tls_free_resources(TepSsl *ssl, TepSslCtx *ctx, int fd) {
    if (ssl) tls_api.SSL_free(ssl);
    if (ctx) tls_api.SSL_CTX_free(ctx);
    if (fd >= 0) close(fd);
}

// Block SIGPIPE around OpenSSL calls that invoke write/send on the socket fd.
typedef struct {
    sigset_t old;
    int restore;
    int drain;
} TepSigpipeGuard;

static TepSigpipeGuard tls_sigpipe_block(void) {
    TepSigpipeGuard g;
    memset(&g, 0, sizeof g);
    sigset_t set;
    sigemptyset(&set);
    sigaddset(&set, SIGPIPE);
    if (pthread_sigmask(SIG_BLOCK, &set, &g.old) == 0) {
        g.restore = 1;
        g.drain = !sigismember(&g.old, SIGPIPE);
    }
    return g;
}

static void tls_sigpipe_unblock(const TepSigpipeGuard *g) {
    if (!g->restore) return;
#ifndef __APPLE__ // Darwin sockets have SO_NOSIGPIPE.
    if (g->drain) {
        sigset_t set;
        sigemptyset(&set);
        sigaddset(&set, SIGPIPE);
        struct timespec zero = {0, 0};
        while (sigtimedwait(&set, NULL, &zero) < 0 && errno == EINTR) {}
    }
#endif
    pthread_sigmask(SIG_SETMASK, &g->old, NULL);
}

static int tls_error_to_errno(const TepSsl *ssl, int rc, int saved_errno, int is_eof_ok) {
    int ssl_err = tls_api.SSL_get_error(ssl, rc);
    if (ssl_err == TEP_SSL_ERROR_WANT_READ || ssl_err == TEP_SSL_ERROR_WANT_WRITE) {
        return -ssl_err;
    }
    if (ssl_err == TEP_SSL_ERROR_ZERO_RETURN) {
        return is_eof_ok ? 0 : ECONNRESET;
    }
    if (ssl_err == TEP_SSL_ERROR_SYSCALL) {
        if (saved_errno) return saved_errno == EAGAIN || saved_errno == EWOULDBLOCK ? ETIMEDOUT : saved_errno;
        return ECONNRESET;
    }
    return EPROTO;
}

static int tls_handshake_loop(TepSsl *ssl, int fd, int server, uint64_t deadline) {
    for (;;) {
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int rc = server ? tls_api.SSL_accept(ssl) : tls_api.SSL_connect(ssl);
        int saved_errno = errno;
        tls_sigpipe_unblock(&g);
        if (rc == 1) return 0;
        int e = tls_error_to_errno(ssl, rc, saved_errno, 0);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            short ev = e == -TEP_SSL_ERROR_WANT_READ ? POLLIN : POLLOUT;
            int perr = net_poll_fd(fd, ev, deadline);
            if (perr) return perr;
            continue;
        }
        tls_api.ERR_clear_error();
        return e ? e : EPROTO;
    }
}

static int tls_file_exists_errno(const char *path, int fallback) {
    struct stat st;
    if (stat(path, &st)) return io_failure();
    return fallback;
}

static int tls_is_ip_literal(const char *host) {
    struct in_addr v4;
    struct in6_addr v6;
    return inet_pton(AF_INET, host, &v4) == 1 || inet_pton(AF_INET6, host, &v6) == 1;
}

int tep_rt_tls_connect(const unsigned char *host, size_t host_len, uint64_t port,
                       uint64_t use_ca, const unsigned char *ca, size_t ca_len,
                       uint64_t timeout_ms, uint64_t *out) {
    int err = tls_ensure_init();
    if (err) return err;
    if (!host_len || port > 65535) return EINVAL;
    if (use_ca && !ca_len) return EINVAL;
    uint64_t deadline;
    err = net_deadline_ms(timeout_ms, &deadline);
    if (err) return err;

    char *host_c = NULL;
    char *ca_c = NULL;
    err = terminated(host, host_len, &host_c);
    if (err) return err;
    if (use_ca) {
        err = terminated(ca, ca_len, &ca_c);
        if (err) { free(host_c); return err; }
    }

    int fd = -1;
    TepSslCtx *ctx = NULL;
    TepSsl *ssl = NULL;

    err = connect_tcp_deadline(host, host_len, port, deadline, 1, &fd);
    if (err) goto fail;

    ctx = tls_api.SSL_CTX_new(tls_api.TLS_client_method());
    if (!ctx) { err = ENOMEM; goto fail; }
    if (tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_SET_MIN_PROTO_VERSION, TEP_TLS1_2_VERSION, NULL) != 1) {
        err = EPROTO;
        goto fail;
    }
    tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_MODE, TEP_SSL_MODE_AUTO_RETRY, NULL);
    // Certificate verification is unconditionally enabled on client contexts.
    tls_api.SSL_CTX_set_verify(ctx, TEP_SSL_VERIFY_PEER, NULL);
    if (use_ca) {
        if (tls_api.SSL_CTX_load_verify_locations(ctx, ca_c, NULL) != 1) {
            err = tls_file_exists_errno(ca_c, EINVAL);
            goto fail;
        }
    } else if (tls_api.SSL_CTX_set_default_verify_paths(ctx) != 1) {
        err = EIO;
        goto fail;
    }

    ssl = tls_api.SSL_new(ctx);
    if (!ssl) { err = ENOMEM; goto fail; }
    if (tls_api.SSL_set_fd(ssl, fd) != 1) { err = EIO; goto fail; }

    TepX509VerifyParam *param = tls_api.SSL_get0_param(ssl);
    if (!param) { err = EIO; goto fail; }
    if (tls_is_ip_literal(host_c)) {
        if (tls_api.X509_VERIFY_PARAM_set1_ip_asc(param, host_c) != 1) {
            err = EINVAL;
            goto fail;
        }
    } else {
        if (tls_api.X509_VERIFY_PARAM_set1_host(param, host_c, strlen(host_c)) != 1) {
            err = EINVAL;
            goto fail;
        }
        if (tls_api.SSL_ctrl(ssl, TEP_SSL_CTRL_SET_TLSEXT_HOSTNAME,
                             TEP_TLSEXT_NAMETYPE_host_name, (void *)host_c) != 1) {
            err = EINVAL;
            goto fail;
        }
    }

    err = tls_handshake_loop(ssl, fd, 0, deadline);
    if (err) goto fail;
    if (tls_api.SSL_get_verify_result(ssl) != TEP_X509_V_OK) {
        err = EPROTO;
        goto fail;
    }

    err = tls_insert_slot(1, fd, ssl, ctx, timeout_ms, out);
    if (err) goto fail;
    free(ca_c);
    free(host_c);
    return 0;

fail:
    tls_api.ERR_clear_error();
    tls_free_resources(ssl, ctx, fd);
    free(ca_c);
    free(host_c);
    return err;
}

int tep_rt_tls_bind(const unsigned char *addr, size_t addr_len, uint64_t port,
                    const unsigned char *cert, size_t cert_len,
                    const unsigned char *key, size_t key_len, uint64_t *out) {
    int err = tls_ensure_init();
    if (err) return err;
    if (!addr_len || !cert_len || !key_len || port > 65535) return EINVAL;

    char *cert_c = NULL;
    char *key_c = NULL;
    err = terminated(cert, cert_len, &cert_c);
    if (err) return err;
    err = terminated(key, key_len, &key_c);
    if (err) { free(cert_c); return err; }

    TepSslCtx *ctx = NULL;
    uint64_t lfd = TEP_CLOSED_FD;

    ctx = tls_api.SSL_CTX_new(tls_api.TLS_server_method());
    if (!ctx) { err = ENOMEM; goto fail; }
    if (tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_SET_MIN_PROTO_VERSION, TEP_TLS1_2_VERSION, NULL) != 1) {
        err = EPROTO;
        goto fail;
    }
    tls_api.SSL_CTX_ctrl(ctx, TEP_SSL_CTRL_MODE, TEP_SSL_MODE_AUTO_RETRY, NULL);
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

    err = open_socket(addr, addr_len, port, SOCK_STREAM, 1, &lfd);
    if (err) goto fail;

    err = tls_insert_slot(2, (int)lfd, NULL, ctx, 0, out);
    if (err) goto fail;
    free(key_c);
    free(cert_c);
    return 0;

fail:
    tls_api.ERR_clear_error();
    tls_free_resources(NULL, ctx, lfd == TEP_CLOSED_FD ? -1 : (int)lfd);
    free(key_c);
    free(cert_c);
    return err;
}

int tep_rt_tls_accept(uint64_t handle, uint64_t *out) {
    int err = tls_ensure_init();
    if (err) return err;
    TepTlsSlot acc;
    err = tls_lookup_slot(handle, 2, &acc);
    if (err) return err;

    uint64_t deadline;
    err = net_deadline_ms(acc.timeout_ms, &deadline);
    if (err) return err;
    if (deadline != UINT64_MAX) {
        err = net_poll_fd(acc.fd, POLLIN, deadline);
        if (err) return err;
    }

    int cfd;
    do { cfd = tep_accept(acc.fd, 1); }
    while (cfd < 0 && errno == EINTR);
    if (cfd < 0) return net_io_error();

    TepSsl *ssl = tls_api.SSL_new(acc.ctx);
    if (!ssl) { close(cfd); return ENOMEM; }
    if (tls_api.SSL_set_fd(ssl, cfd) != 1) {
        tls_free_resources(ssl, NULL, cfd);
        return EIO;
    }
    err = tls_handshake_loop(ssl, cfd, 1, deadline);
    if (err) {
        tls_api.ERR_clear_error();
        tls_free_resources(ssl, NULL, cfd);
        return err;
    }
    // SSL_new(acc.ctx) retains OpenSSL's internal refcount on acc.ctx, so stream.ctx is NULL.
    err = tls_insert_slot(1, cfd, ssl, NULL, acc.timeout_ms, out);
    if (err) {
        tls_free_resources(ssl, NULL, cfd);
        return err;
    }
    return 0;
}

int tep_rt_tls_read(uint64_t handle, size_t limit, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    int err = tls_ensure_init();
    if (err) return err;
    if (!limit || limit > 16777216) return EINVAL;
    TepTlsSlot s;
    err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    uint64_t deadline;
    err = net_deadline_ms(s.timeout_ms, &deadline);
    if (err) return err;
    if (!grow(out, limit, 1)) return ENOMEM;
    int chunk = limit > (size_t)INT_MAX ? INT_MAX : (int)limit;

    for (;;) {
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int n = tls_api.SSL_read(s.ssl, out->data, chunk);
        int saved_errno = errno;
        tls_sigpipe_unblock(&g);
        if (n > 0) {
            out->len = (size_t)n;
            return 0;
        }
        int e = tls_error_to_errno(s.ssl, n, saved_errno, 1);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            short ev = e == -TEP_SSL_ERROR_WANT_READ ? POLLIN : POLLOUT;
            int perr = net_poll_fd(s.fd, ev, deadline);
            if (perr) return finish_bytes(out, 0, perr);
            continue;
        }
        if (e == 0) {
            out->len = 0;
            return 0;
        }
        tls_api.ERR_clear_error();
        return finish_bytes(out, 0, e);
    }
}

int tep_rt_tls_write(uint64_t handle, const unsigned char *data, size_t n) {
    int err = tls_ensure_init();
    if (err) return err;
    TepTlsSlot s;
    err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    uint64_t deadline;
    err = net_deadline_ms(s.timeout_ms, &deadline);
    if (err) return err;

    while (n) {
        int chunk = n > (size_t)INT_MAX ? INT_MAX : (int)n;
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int k = tls_api.SSL_write(s.ssl, data, chunk);
        int saved_errno = errno;
        tls_sigpipe_unblock(&g);
        if (k > 0) {
            data += (size_t)k;
            n -= (size_t)k;
            continue;
        }
        int e = tls_error_to_errno(s.ssl, k, saved_errno, 0);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            short ev = e == -TEP_SSL_ERROR_WANT_READ ? POLLIN : POLLOUT;
            int perr = net_poll_fd(s.fd, ev, deadline);
            if (perr) return perr;
            continue;
        }
        tls_api.ERR_clear_error();
        return e ? e : EPIPE;
    }
    return 0;
}

int tep_rt_tls_timeout(uint64_t handle, uint64_t ms) {
    return tls_set_slot_timeout(handle, ms);
}

int tep_rt_tls_port(uint64_t handle, uint64_t *out) {
    TepTlsSlot s;
    int err = tls_lookup_slot(handle, 2, &s);
    if (err) err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    return tep_rt_port((uint64_t)s.fd, out);
}

int tep_rt_tls_local_addr(uint64_t handle, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    TepTlsSlot s;
    int err = tls_lookup_slot(handle, 2, &s);
    if (err) err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    return tep_rt_local_addr((uint64_t)s.fd, out);
}

int tep_rt_tls_peer_addr(uint64_t handle, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    TepTlsSlot s;
    int err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    return tep_rt_peer_addr((uint64_t)s.fd, out);
}

int tep_rt_tls_shutdown(uint64_t handle) {
    int err = tls_ensure_init();
    if (err) return err;
    TepTlsSlot s;
    err = tls_lookup_slot(handle, 1, &s);
    if (err) return err;
    uint64_t deadline;
    err = net_deadline_ms(s.timeout_ms ? s.timeout_ms : 2000u, &deadline);
    if (err) return err;
    for (;;) {
        tls_api.ERR_clear_error();
        errno = 0;
        TepSigpipeGuard g = tls_sigpipe_block();
        int rc = tls_api.SSL_shutdown(s.ssl);
        int saved_errno = errno;
        tls_sigpipe_unblock(&g);
        // 0 means close_notify was sent (peer has not replied yet); 1 means bidirectional close.
        if (rc == 0 || rc == 1) return 0;
        int e = tls_error_to_errno(s.ssl, rc, saved_errno, 1);
        if (e == -TEP_SSL_ERROR_WANT_READ || e == -TEP_SSL_ERROR_WANT_WRITE) {
            short ev = e == -TEP_SSL_ERROR_WANT_READ ? POLLIN : POLLOUT;
            int perr = net_poll_fd(s.fd, ev, deadline);
            if (perr) return 0;
            continue;
        }
        tls_api.ERR_clear_error();
        return e == EPIPE || e == ECONNRESET ? 0 : e;
    }
}

int tep_rt_tls_close(uint64_t handle) {
    TepTlsSlot s;
    if (!tls_take_slot(handle, &s)) return 0;
    int err = tls_ensure_init();
    if (!err) {
        tls_api.ERR_clear_error();
        tls_free_resources(s.ssl, s.ctx, s.fd);
    } else if (s.fd >= 0) {
        close(s.fd);
    }
    return 0;
}
