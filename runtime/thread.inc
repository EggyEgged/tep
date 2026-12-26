// POSIX pthread multithreading, scoped threads, parking, TLS, and thread pools.
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <time.h>
#include <unistd.h>

#ifndef TEP_DROP_FN_DEFINED
#define TEP_DROP_FN_DEFINED
typedef void (*TepDropFn)(void *);
#endif
typedef void (*TepThreadEntry)(void *env, void *ret_out);

static _Alignas(max_align_t) unsigned char tep_thread_zst_storage;

static int tep_thread_alloc_slot(size_t size, size_t align, void **out) {
    if (!out) return EINVAL;
    if (size == 0) {
        if (align <= _Alignof(max_align_t)) {
            *out = &tep_thread_zst_storage;
            return 0;
        }
        size = 1;
    }
    size_t a = align < sizeof(void *) ? sizeof(void *) : align;
    if ((a & (a - 1)) != 0) {
        size_t p = sizeof(void *);
        while (p < a) {
            if (p > SIZE_MAX / 2) return EINVAL;
            p *= 2;
        }
        a = p;
    }
    void *ptr = NULL;
    int rc = posix_memalign(&ptr, a, size);
    if (rc != 0) return rc;
    *out = ptr;
    return 0;
}

static void tep_thread_free_slot(void *ptr) {
    if (ptr != NULL && ptr != &tep_thread_zst_storage) free(ptr);
}

static void tep_thread_sleep_parts(uint64_t sec, long nsec) {
    uint64_t max_s = sizeof(time_t) >= 8 ? (uint64_t)INT64_MAX : (uint64_t)INT32_MAX;
    while (sec > 0 || nsec > 0) {
        uint64_t chunk_s = sec > max_s ? max_s : sec;
        struct timespec req;
        struct timespec rem;
        req.tv_sec = (time_t)chunk_s;
        req.tv_nsec = sec > max_s ? 0 : nsec;
        sec -= chunk_s;
        if (chunk_s == max_s && sec > 0) {
            /* Keep nsec for the final chunk. */
        } else {
            nsec = 0;
        }
        while (nanosleep(&req, &rem) == -1 && errno == EINTR) {
            req = rem;
        }
    }
}

static size_t tep_thread_copy_name_out(const char *src, size_t len, char *buf, size_t cap) {
    if (!src || !buf || len == 0 || cap == 0) return 0;
    size_t n = len < cap ? len : cap;
    memcpy(buf, src, n);
    return n;
}

#if defined(__linux__)
static void tep_thread_set_os_name(const char *name, size_t len) {
    if (!name || len == 0) return;
    char os_name[16];
    size_t n = len < 15 ? len : 15;
    for (size_t i = 0; i < n; ++i) {
        if (name[i] == '\0') {
            n = i;
            break;
        }
        os_name[i] = name[i];
    }
    os_name[n] = '\0';
    if (n > 0) (void)pthread_setname_np(pthread_self(), os_name);
}

static size_t tep_thread_get_os_name(char *buf, size_t cap) {
    if (!buf || cap == 0) return 0;
    char os_name[16];
    os_name[0] = '\0';
    if (pthread_getname_np(pthread_self(), os_name, sizeof os_name) != 0) return 0;
    size_t len = strnlen(os_name, sizeof os_name);
    return tep_thread_copy_name_out(os_name, len, buf, cap);
}
#else
static void tep_thread_set_os_name(const char *name, size_t len) {
    (void)name;
    (void)len;
}

static size_t tep_thread_get_os_name(char *buf, size_t cap) {
    (void)buf;
    (void)cap;
    return 0;
}
#endif

// ---- Parker and thread-ID registry ----

typedef struct TepParker {
    _Atomic size_t refs;
    pthread_mutex_t mu;
    pthread_cond_t cv;
    int token;
} TepParker;

static TepParker *tep_parker_new(void) {
    TepParker *p = (TepParker *)calloc(1, sizeof(*p));
    if (!p) return NULL;
    atomic_init(&p->refs, 1);
    if (pthread_mutex_init(&p->mu, NULL) != 0) {
        free(p);
        return NULL;
    }
    pthread_condattr_t attr;
    if (pthread_condattr_init(&attr) != 0) {
        pthread_mutex_destroy(&p->mu);
        free(p);
        return NULL;
    }
#if defined(__APPLE__) || defined(_WIN32)
    int rc = 0;
#else
    int rc = pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
#endif
    if (rc == 0) rc = pthread_cond_init(&p->cv, &attr);
    pthread_condattr_destroy(&attr);
    if (rc != 0) {
        pthread_mutex_destroy(&p->mu);
        free(p);
        return NULL;
    }
    p->token = 0;
    return p;
}

static void tep_parker_retain(TepParker *p) {
    atomic_fetch_add_explicit(&p->refs, 1, memory_order_relaxed);
}

static void tep_parker_release(TepParker *p) {
    if (!p) return;
    if (atomic_fetch_sub_explicit(&p->refs, 1, memory_order_acq_rel) == 1) {
        pthread_cond_destroy(&p->cv);
        pthread_mutex_destroy(&p->mu);
        free(p);
    }
}

static void tep_parker_unpark(TepParker *p) {
    if (!p) return;
    pthread_mutex_lock(&p->mu);
    p->token = 1;
    pthread_cond_signal(&p->cv);
    pthread_mutex_unlock(&p->mu);
}

static void tep_parker_park(TepParker *p) {
    pthread_mutex_lock(&p->mu);
    while (!p->token) {
        pthread_cond_wait(&p->cv, &p->mu);
    }
    p->token = 0;
    pthread_mutex_unlock(&p->mu);
}

static int tep_parker_park_timeout_ms(TepParker *p, uint64_t ms) {
    pthread_mutex_lock(&p->mu);
    if (p->token) {
        p->token = 0;
        pthread_mutex_unlock(&p->mu);
        return 0;
    }
    if (ms == 0) {
        pthread_mutex_unlock(&p->mu);
        return 1;
    }
    struct timespec deadline;
    if (clock_gettime(CLOCK_MONOTONIC, &deadline) != 0) {
        pthread_mutex_unlock(&p->mu);
        tep_rt_panic("thread", "clock_gettime failed", 20);
    }
    uint64_t add_sec = ms / 1000;
    long add_nsec = (long)((ms % 1000) * 1000000ULL);
    long nsec = deadline.tv_nsec + add_nsec;
    if (nsec >= 1000000000L) {
        nsec -= 1000000000L;
        if (add_sec < UINT64_MAX) add_sec += 1;
        else {
            while (!p->token) pthread_cond_wait(&p->cv, &p->mu);
            p->token = 0;
            pthread_mutex_unlock(&p->mu);
            return 0;
        }
    }
    uint64_t max_s = sizeof(time_t) >= 8 ? (uint64_t)INT64_MAX : (uint64_t)INT32_MAX;
    if (add_sec > max_s || (deadline.tv_sec >= 0 && (uint64_t)deadline.tv_sec > max_s - add_sec)) {
        while (!p->token) pthread_cond_wait(&p->cv, &p->mu);
        p->token = 0;
        pthread_mutex_unlock(&p->mu);
        return 0;
    }
    deadline.tv_sec += (time_t)add_sec;
    deadline.tv_nsec = nsec;
    int timed_out = 0;
    while (!p->token) {
        int rc = tep_cond_wait_until(&p->cv, &p->mu, &deadline);
        if (rc == ETIMEDOUT) {
            if (!p->token) timed_out = 1;
            break;
        }
    }
    if (!timed_out) p->token = 0;
    pthread_mutex_unlock(&p->mu);
    return timed_out;
}

typedef struct TepParkerEntry {
    uint64_t tid;
    TepParker *parker;
    unsigned char state; /* 0 = empty, 1 = occupied, 2 = tombstone */
} TepParkerEntry;

static pthread_mutex_t g_tep_parker_mu = PTHREAD_MUTEX_INITIALIZER;
static TepParkerEntry *g_tep_parker_entries = NULL;
static size_t g_tep_parker_cap = 0;
static size_t g_tep_parker_count = 0;
static size_t g_tep_parker_tombstones = 0;

static size_t tep_parker_hash(uint64_t x) {
    x ^= x >> 30;
    x *= 0xbf58476d1ce4e5b9ULL;
    x ^= x >> 27;
    x *= 0x94d049bb133111ebULL;
    x ^= x >> 31;
    return (size_t)x;
}

static int tep_parker_registry_rehash_locked(size_t new_cap) {
    if (new_cap > SIZE_MAX / sizeof(TepParkerEntry)) return ENOMEM;
    TepParkerEntry *table = (TepParkerEntry *)calloc(new_cap, sizeof(TepParkerEntry));
    if (!table) return ENOMEM;
    size_t mask = new_cap - 1;
    for (size_t i = 0; i < g_tep_parker_cap; ++i) {
        if (g_tep_parker_entries[i].state == 1) {
            size_t idx = tep_parker_hash(g_tep_parker_entries[i].tid) & mask;
            while (table[idx].state == 1) idx = (idx + 1) & mask;
            table[idx] = g_tep_parker_entries[i];
        }
    }
    free(g_tep_parker_entries);
    g_tep_parker_entries = table;
    g_tep_parker_cap = new_cap;
    g_tep_parker_tombstones = 0;
    return 0;
}

static int tep_parker_registry_add(uint64_t tid, TepParker *parker) {
    pthread_mutex_lock(&g_tep_parker_mu);
    if (g_tep_parker_cap == 0 ||
        (g_tep_parker_count + g_tep_parker_tombstones + 1) * 10 >= g_tep_parker_cap * 7) {
        size_t new_cap = g_tep_parker_cap == 0 ? 64 : g_tep_parker_cap;
        if (g_tep_parker_count * 2 >= new_cap) {
            if (new_cap > SIZE_MAX / 2) {
                pthread_mutex_unlock(&g_tep_parker_mu);
                return ENOMEM;
            }
            new_cap *= 2;
        }
        int rc = tep_parker_registry_rehash_locked(new_cap);
        if (rc != 0) {
            pthread_mutex_unlock(&g_tep_parker_mu);
            return rc;
        }
    }
    size_t mask = g_tep_parker_cap - 1;
    size_t idx = tep_parker_hash(tid) & mask;
    size_t first_tomb = g_tep_parker_cap;
    while (g_tep_parker_entries[idx].state != 0) {
        if (g_tep_parker_entries[idx].state == 2 && first_tomb == g_tep_parker_cap) {
            first_tomb = idx;
        }
        idx = (idx + 1) & mask;
    }
    if (first_tomb != g_tep_parker_cap) {
        idx = first_tomb;
        g_tep_parker_tombstones -= 1;
    }
    tep_parker_retain(parker);
    g_tep_parker_entries[idx].tid = tid;
    g_tep_parker_entries[idx].parker = parker;
    g_tep_parker_entries[idx].state = 1;
    g_tep_parker_count += 1;
    pthread_mutex_unlock(&g_tep_parker_mu);
    return 0;
}

static void tep_parker_registry_remove(uint64_t tid) {
    TepParker *found = NULL;
    pthread_mutex_lock(&g_tep_parker_mu);
    if (g_tep_parker_cap > 0) {
        size_t mask = g_tep_parker_cap - 1;
        size_t idx = tep_parker_hash(tid) & mask;
        while (g_tep_parker_entries[idx].state != 0) {
            if (g_tep_parker_entries[idx].state == 1 &&
                g_tep_parker_entries[idx].tid == tid) {
                found = g_tep_parker_entries[idx].parker;
                g_tep_parker_entries[idx].tid = 0;
                g_tep_parker_entries[idx].parker = NULL;
                g_tep_parker_entries[idx].state = 2;
                g_tep_parker_count -= 1;
                g_tep_parker_tombstones += 1;
                break;
            }
            idx = (idx + 1) & mask;
        }
    }
    pthread_mutex_unlock(&g_tep_parker_mu);
    if (found) tep_parker_release(found);
}

static TepParker *tep_parker_registry_lookup(uint64_t tid) {
    TepParker *found = NULL;
    pthread_mutex_lock(&g_tep_parker_mu);
    if (g_tep_parker_cap > 0) {
        size_t mask = g_tep_parker_cap - 1;
        size_t idx = tep_parker_hash(tid) & mask;
        while (g_tep_parker_entries[idx].state != 0) {
            if (g_tep_parker_entries[idx].state == 1 &&
                g_tep_parker_entries[idx].tid == tid) {
                found = g_tep_parker_entries[idx].parker;
                tep_parker_retain(found);
                break;
            }
            idx = (idx + 1) & mask;
        }
    }
    pthread_mutex_unlock(&g_tep_parker_mu);
    return found;
}

// ---- Current thread metadata ----

typedef struct TepCurrentThread {
    uint64_t tid;
    TepParker *parker;
    char *name;
    size_t name_len;
    int is_spawned;
} TepCurrentThread;

static pthread_once_t g_tep_thread_once = PTHREAD_ONCE_INIT;
static pthread_key_t g_tep_current_key;
static _Atomic int g_tep_main_tid_taken = 0;
static _Atomic uint64_t g_tep_next_tid = 2;

static uint64_t tep_thread_next_id(void) {
    return atomic_fetch_add_explicit(&g_tep_next_tid, 1, memory_order_relaxed);
}

static uint64_t tep_thread_lazy_id(void) {
    int expected = 0;
    if (atomic_compare_exchange_strong_explicit(
            &g_tep_main_tid_taken, &expected, 1,
            memory_order_acq_rel, memory_order_relaxed)) {
        return 1;
    }
    return tep_thread_next_id();
}

static void tep_current_thread_destroy(TepCurrentThread *ct) {
    if (!ct) return;
    tep_parker_registry_remove(ct->tid);
    tep_parker_release(ct->parker);
    free(ct->name);
    free(ct);
}

static void tep_current_thread_dtor(void *ptr) {
    tep_current_thread_destroy((TepCurrentThread *)ptr);
}

static void tep_thread_atexit(void) {
    TepCurrentThread *ct = (TepCurrentThread *)pthread_getspecific(g_tep_current_key);
    if (ct) {
        (void)pthread_setspecific(g_tep_current_key, NULL);
        tep_current_thread_destroy(ct);
    }
    pthread_mutex_lock(&g_tep_parker_mu);
    if (g_tep_parker_count == 0) {
        free(g_tep_parker_entries);
        g_tep_parker_entries = NULL;
        g_tep_parker_cap = 0;
        g_tep_parker_tombstones = 0;
    }
    pthread_mutex_unlock(&g_tep_parker_mu);
}

static void tep_thread_global_init(void) {
    if (pthread_key_create(&g_tep_current_key, tep_current_thread_dtor) != 0) {
        tep_rt_panic("thread", "pthread_key_create failed", 25);
    }
    (void)atexit(tep_thread_atexit);
}

static void tep_thread_ensure_init(void) {
    if (pthread_once(&g_tep_thread_once, tep_thread_global_init) != 0) {
        tep_rt_panic("thread", "pthread_once failed", 19);
    }
}

static TepCurrentThread *tep_current_thread_create(uint64_t tid, TepParker *parker,
                                                   const char *name, size_t name_len,
                                                   int is_spawned) {
    TepCurrentThread *ct = (TepCurrentThread *)calloc(1, sizeof(*ct));
    if (!ct) return NULL;
    if (name_len > 0) {
        ct->name = (char *)malloc(name_len);
        if (!ct->name) {
            free(ct);
            return NULL;
        }
        memcpy(ct->name, name, name_len);
        ct->name_len = name_len;
    }
    tep_parker_retain(parker);
    ct->tid = tid;
    ct->parker = parker;
    ct->is_spawned = is_spawned;
    return ct;
}

static TepCurrentThread *tep_current_thread_get(void) {
    tep_thread_ensure_init();
    TepCurrentThread *ct = (TepCurrentThread *)pthread_getspecific(g_tep_current_key);
    if (ct) return ct;
    uint64_t tid = tep_thread_lazy_id();
    TepParker *parker = tep_parker_new();
    if (!parker) tep_rt_panic("thread", "parker allocation failed", 24);
    ct = tep_current_thread_create(tid, parker, NULL, 0, 0);
    tep_parker_release(parker);
    if (!ct) tep_rt_panic("thread", "current thread allocation failed", 32);
    if (tep_parker_registry_add(ct->tid, ct->parker) != 0) {
        tep_parker_release(ct->parker);
        free(ct->name);
        free(ct);
        tep_rt_panic("thread", "parker registry allocation failed", 33);
    }
    if (pthread_setspecific(g_tep_current_key, ct) != 0) {
        tep_current_thread_destroy(ct);
        tep_rt_panic("thread", "pthread_setspecific failed", 26);
    }
    return ct;
}

// ---- Thread spawn / join / detach ----

enum {
    TEP_THREAD_RUNNING = 0,
    TEP_THREAD_FINISHED = 1,
    TEP_THREAD_DETACHED = 2
};

typedef struct TepThreadHandle {
    pthread_t pthread;
    uint64_t tid;
    char *name;
    size_t name_len;
    TepThreadEntry entry;
    void *env_buf;
    _Alignas(void *) unsigned char inline_env[sizeof(void *)];
    void *ret_buf;
    size_t ret_size;
    TepDropFn ret_drop;
    TepParker *parker;
    TepCurrentThread *init_ct;
    _Atomic int state;
    _Atomic int joined;
    unsigned char is_scoped, inline_ret;
} TepThreadHandle;

static void tep_thread_free_result(TepThreadHandle *h) {
    if (!h->inline_ret) tep_thread_free_slot(h->ret_buf);
}

static void *tep_thread_trampoline(void *arg) {
    TepThreadHandle *h = (TepThreadHandle *)arg;
    TepCurrentThread *ct = h->init_ct;
    if (pthread_setspecific(g_tep_current_key, ct) != 0) {
        tep_current_thread_destroy(ct);
        tep_rt_panic("thread", "pthread_setspecific failed", 26);
    }
    if (h->name_len > 0) {
        tep_thread_set_os_name(h->name, h->name_len);
    }

    TepThreadEntry entry = h->entry;
    void *env_buf = h->env_buf;
    void *ret_buf = h->ret_buf;
    entry(env_buf, ret_buf);
    if (env_buf != h->inline_env) tep_thread_free_slot(env_buf);

    if (!h->is_scoped) {
        int expected = TEP_THREAD_RUNNING;
        if (!atomic_compare_exchange_strong_explicit(
                &h->state, &expected, TEP_THREAD_FINISHED,
                memory_order_acq_rel, memory_order_acquire)) {
            if (h->ret_drop) h->ret_drop(h->ret_buf);
            tep_thread_free_result(h);
            tep_parker_release(h->parker);
            free(h->name);
            free(h);
        }
    }
    return NULL;
}

static int tep_thread_spawn_common(TepThreadEntry entry,
                                   const void *env_src, size_t env_size, size_t env_align,
                                   TepDropFn env_drop,
                                   size_t ret_size, size_t ret_align, TepDropFn ret_drop,
                                   size_t stack_size,
                                   const char *name_ptr, size_t name_len,
                                   int is_scoped, void **out_handle) {
    if (!entry || !out_handle) return EINVAL;
    if (env_size > 0 && !env_src) return EINVAL;
    if (name_len > 0 && !name_ptr) return EINVAL;
    *out_handle = NULL;
    tep_thread_ensure_init();

    // The entry owns its captures after a successful spawn. A one-word
    // capture fits where the unused drop pointer previously lived.
    (void)env_drop;
    int inline_ret = ret_size && ret_size <= sizeof(void *)
                     && ret_align <= _Alignof(TepThreadHandle);
    TepThreadHandle *h = calloc(1, sizeof(*h) + (inline_ret ? ret_size : 0));
    if (!h) return ENOMEM;
    int rc;
    if (env_size && env_size <= sizeof(h->inline_env) && env_align <= _Alignof(void *)) {
        h->env_buf = h->inline_env;
    } else {
        rc = tep_thread_alloc_slot(env_size, env_align, &h->env_buf);
        if (rc != 0) {
            free(h);
            return rc;
        }
    }
    if (env_size) memcpy(h->env_buf, env_src, env_size);

    if (inline_ret) {
        h->ret_buf = h + 1;
        h->inline_ret = 1;
    } else {
        rc = tep_thread_alloc_slot(ret_size, ret_align, &h->ret_buf);
        if (rc != 0) goto fail_drop_env;
        if (ret_size) memset(h->ret_buf, 0, ret_size);
    }

    if (name_len > 0) {
        h->name = (char *)malloc(name_len);
        if (!h->name) {
            rc = ENOMEM;
            goto fail_drop_env;
        }
        memcpy(h->name, name_ptr, name_len);
        h->name_len = name_len;
    }

    h->parker = tep_parker_new();
    if (!h->parker) {
        rc = ENOMEM;
        goto fail_drop_env;
    }

    h->tid = tep_thread_next_id();
    h->entry = entry;
    h->ret_size = ret_size;
    h->ret_drop = ret_drop;
    h->is_scoped = is_scoped;
    atomic_init(&h->state, TEP_THREAD_RUNNING);
    atomic_init(&h->joined, 0);

    h->init_ct = tep_current_thread_create(h->tid, h->parker, h->name, h->name_len, 1);
    if (!h->init_ct) {
        rc = ENOMEM;
        goto fail_drop_env;
    }
    rc = tep_parker_registry_add(h->tid, h->parker);
    if (rc != 0) {
        tep_parker_release(h->init_ct->parker);
        free(h->init_ct->name);
        free(h->init_ct);
        h->init_ct = NULL;
        goto fail_drop_env;
    }

    pthread_attr_t attr;
    pthread_attr_t *attr_ptr = NULL;
    if (stack_size > 0) {
        rc = pthread_attr_init(&attr);
        if (rc != 0) goto fail_unregister;
        rc = pthread_attr_setstacksize(&attr, stack_size);
        if (rc != 0) {
            pthread_attr_destroy(&attr);
            goto fail_unregister;
        }
        attr_ptr = &attr;
    }

    rc = pthread_create(&h->pthread, attr_ptr, tep_thread_trampoline, h);
    if (attr_ptr) pthread_attr_destroy(attr_ptr);
    if (rc != 0) goto fail_unregister;

    *out_handle = h;
    return 0;

fail_unregister:
    tep_current_thread_destroy(h->init_ct);
    h->init_ct = NULL;
fail_drop_env:
    // On failure the caller still owns the environment and drops it outside the scope lock.
    if (h->env_buf != h->inline_env) tep_thread_free_slot(h->env_buf);
    tep_thread_free_result(h);
    tep_parker_release(h->parker);
    free(h->name);
    free(h);
    return rc;
}

int tep_rt_thread_spawn(TepThreadEntry entry,
                        const void *env_src, size_t env_size, size_t env_align,
                        TepDropFn env_drop,
                        size_t ret_size, size_t ret_align, TepDropFn ret_drop,
                        size_t stack_size,
                        const char *name_ptr, size_t name_len,
                        void **out_handle) {
    return tep_thread_spawn_common(entry, env_src, env_size, env_align, env_drop,
                                   ret_size, ret_align, ret_drop, stack_size,
                                   name_ptr, name_len, 0, out_handle);
}

void tep_rt_thread_join(void *handle, void *out_ret) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    if (!h) return;
    if (h->is_scoped) tep_rt_panic("thread", "cannot join scoped handle with thread_join", 41);
    (void)pthread_join(h->pthread, NULL);
    if (h->ret_size > 0 && out_ret) memcpy(out_ret, h->ret_buf, h->ret_size);
    tep_thread_free_result(h);
    tep_parker_release(h->parker);
    free(h->name);
    free(h);
}

void tep_rt_thread_detach_or_drop(void *handle) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    if (!h) return;
    if (h->is_scoped) tep_rt_panic("thread", "cannot detach scoped handle", 27);
    pthread_t pt = h->pthread;
    int expected = TEP_THREAD_RUNNING;
    if (atomic_compare_exchange_strong_explicit(
            &h->state, &expected, TEP_THREAD_DETACHED,
            memory_order_acq_rel, memory_order_acquire)) {
        (void)pthread_detach(pt);
    } else {
        (void)pthread_join(pt, NULL);
        if (h->ret_drop) h->ret_drop(h->ret_buf);
        tep_thread_free_result(h);
        tep_parker_release(h->parker);
        free(h->name);
        free(h);
    }
}

uint64_t tep_rt_thread_handle_id(void *handle) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    return h ? h->tid : 0;
}

size_t tep_rt_thread_handle_name(void *handle, char *buf, size_t cap) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    if (!h) return 0;
    return tep_thread_copy_name_out(h->name, h->name_len, buf, cap);
}

void tep_rt_thread_handle_unpark(void *handle) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    if (!h) return;
    tep_parker_unpark(h->parker);
}

// ---- Scoped threads ----

typedef struct TepScope {
    pthread_mutex_t mu;
    TepThreadHandle **handles;
    size_t len;
    size_t cap;
} TepScope;

void *tep_rt_scope_new(void) {
    TepScope *s = (TepScope *)calloc(1, sizeof(*s));
    if (!s) return NULL;
    if (pthread_mutex_init(&s->mu, NULL) != 0) {
        free(s);
        return NULL;
    }
    return s;
}

static int tep_scope_reserve_locked(TepScope *s) {
    if (s->len < s->cap) return 0;
    if (s->cap > SIZE_MAX / 2) return ENOMEM;
    size_t new_cap = s->cap == 0 ? 8 : s->cap * 2;
    if (new_cap > SIZE_MAX / sizeof(*s->handles)) return ENOMEM;
    TepThreadHandle **next = (TepThreadHandle **)realloc(s->handles, new_cap * sizeof(*s->handles));
    if (!next) return ENOMEM;
    s->handles = next;
    s->cap = new_cap;
    return 0;
}

int tep_rt_scope_spawn(void *scope, TepThreadEntry entry,
                       const void *env_src, size_t env_size, size_t env_align,
                       TepDropFn env_drop,
                       size_t ret_size, size_t ret_align, TepDropFn ret_drop,
                       size_t stack_size,
                       const char *name_ptr, size_t name_len,
                       void **out_handle) {
    TepScope *s = (TepScope *)scope;
    if (!s || !entry || !out_handle) return EINVAL;
    *out_handle = NULL;

    pthread_mutex_lock(&s->mu);
    int rc = tep_scope_reserve_locked(s);
    if (rc != 0) {
        pthread_mutex_unlock(&s->mu);
        return rc;
    }
    void *raw = NULL;
    rc = tep_thread_spawn_common(entry, env_src, env_size, env_align, env_drop,
                                 ret_size, ret_align, ret_drop, stack_size,
                                 name_ptr, name_len, 1, &raw);
    if (rc == 0) {
        s->handles[s->len++] = (TepThreadHandle *)raw;
        *out_handle = raw;
    }
    pthread_mutex_unlock(&s->mu);
    return rc;
}

void tep_rt_scope_join(void *handle, void *out_ret) {
    TepThreadHandle *h = (TepThreadHandle *)handle;
    if (!h) return;
    if (!h->is_scoped) tep_rt_panic("thread", "scope_join called on non-scoped handle", 38);
    if (atomic_exchange_explicit(&h->joined, 1, memory_order_acq_rel) != 0) return;
    (void)pthread_join(h->pthread, NULL);
    if (h->ret_size > 0 && out_ret) memcpy(out_ret, h->ret_buf, h->ret_size);
    if (!out_ret && h->ret_drop) h->ret_drop(h->ret_buf);
    tep_thread_free_result(h);
    h->ret_buf = NULL;
}

void tep_rt_scope_finish(void *scope) {
    TepScope *s = (TepScope *)scope;
    if (!s) return;
    for (;;) {
        pthread_mutex_lock(&s->mu);
        if (s->len == 0) {
            pthread_mutex_unlock(&s->mu);
            break;
        }
        TepThreadHandle *h = s->handles[--s->len];
        pthread_mutex_unlock(&s->mu);

        if (atomic_exchange_explicit(&h->joined, 1, memory_order_acq_rel) == 0) {
            (void)pthread_join(h->pthread, NULL);
            if (h->ret_drop) h->ret_drop(h->ret_buf);
            tep_thread_free_result(h);
            h->ret_buf = NULL;
        }
        tep_parker_release(h->parker);
        free(h->name);
        free(h);
    }
    pthread_mutex_destroy(&s->mu);
    free(s->handles);
    free(s);
}

// ---- Current thread / timing / parallelism / parking ----

uint64_t tep_rt_thread_current_id(void) {
    return tep_current_thread_get()->tid;
}

size_t tep_rt_thread_current_name(char *buf, size_t cap) {
    TepCurrentThread *ct = tep_current_thread_get();
    if (ct->is_spawned) {
        return tep_thread_copy_name_out(ct->name, ct->name_len, buf, cap);
    }
    return tep_thread_get_os_name(buf, cap);
}

void tep_rt_thread_sleep_ms(uint64_t ms) {
    tep_thread_sleep_parts(ms / 1000, (long)((ms % 1000) * 1000000ULL));
}

void tep_rt_thread_sleep_ns(uint64_t ns) {
    tep_thread_sleep_parts(ns / 1000000000ULL, (long)(ns % 1000000000ULL));
}

void tep_rt_thread_yield(void) {
    (void)sched_yield();
}

size_t tep_rt_thread_available_parallelism(void) {
    long n = tep_online_cpus();
    return n > 0 ? (size_t)n : 1;
}

void tep_rt_thread_park(void) {
    tep_parker_park(tep_current_thread_get()->parker);
}

int tep_rt_thread_park_timeout_ms(uint64_t ms) {
    return tep_parker_park_timeout_ms(tep_current_thread_get()->parker, ms);
}

void tep_rt_thread_unpark_id(uint64_t id) {
    if (id == 0) return;
    TepParker *p = tep_parker_registry_lookup(id);
    if (!p) return;
    tep_parker_unpark(p);
    tep_parker_release(p);
}

// ---- Thread-local storage (TLS) ----

typedef struct TepThreadTls {
    pthread_key_t key;
    size_t size;
    size_t align;
    TepThreadEntry init_fn;
    void *init_env;
    TepDropFn init_env_drop;
    TepDropFn elem_drop;
} TepThreadTls;

typedef struct TepThreadTlsSlot {
    int borrowed;
    void *data;
    TepDropFn elem_drop;
} TepThreadTlsSlot;

static void tep_thread_tls_slot_destroy(TepThreadTlsSlot *slot) {
    if (!slot) return;
    if (slot->elem_drop) slot->elem_drop(slot->data);
    tep_thread_free_slot(slot->data);
    free(slot);
}

static void tep_thread_tls_slot_dtor(void *ptr) {
    tep_thread_tls_slot_destroy((TepThreadTlsSlot *)ptr);
}

void *tep_rt_tls_create(size_t size, size_t align, TepThreadEntry init_fn,
                        const void *init_env, size_t init_env_size, size_t init_env_align,
                        TepDropFn init_env_drop, TepDropFn elem_drop) {
    if (init_env_size > 0 && !init_env) return NULL;
    TepThreadTls *tls = (TepThreadTls *)calloc(1, sizeof(*tls));
    if (!tls) return NULL;
    if (tep_thread_alloc_slot(init_env_size, init_env_align, &tls->init_env) != 0) {
        free(tls);
        return NULL;
    }
    if (init_env_size > 0) memcpy(tls->init_env, init_env, init_env_size);
    if (pthread_key_create(&tls->key, tep_thread_tls_slot_dtor) != 0) {
        tep_thread_free_slot(tls->init_env);
        free(tls);
        return NULL;
    }
    tls->size = size;
    tls->align = align;
    tls->init_fn = init_fn;
    tls->init_env_drop = init_env_drop;
    tls->elem_drop = elem_drop;
    return tls;
}

void *tep_rt_tls_get_or_init(void *tls_ptr) {
    TepThreadTls *tls = (TepThreadTls *)tls_ptr;
    if (!tls) return NULL;
    TepThreadTlsSlot *slot = (TepThreadTlsSlot *)pthread_getspecific(tls->key);
    if (slot) {
        if (slot->borrowed) tep_rt_panic("tls", "recursive TLS access", 20);
        slot->borrowed = 1;
        return slot->data;
    }

    slot = (TepThreadTlsSlot *)malloc(sizeof(*slot));
    if (!slot) tep_rt_panic("tls", "slot allocation failed", 22);
    if (tep_thread_alloc_slot(tls->size, tls->align, &slot->data) != 0) {
        free(slot);
        tep_rt_panic("tls", "value allocation failed", 23);
    }
    slot->borrowed = 1;
    slot->elem_drop = tls->elem_drop;
    if (tls->init_fn) {
        tls->init_fn(tls->init_env, slot->data);
    } else if (tls->size > 0) {
        memset(slot->data, 0, tls->size);
    }
    if (pthread_setspecific(tls->key, slot) != 0) {
        tep_thread_tls_slot_destroy(slot);
        tep_rt_panic("tls", "pthread_setspecific failed", 26);
    }
    return slot->data;
}

void tep_rt_tls_release(void *tls_ptr) {
    TepThreadTls *tls = (TepThreadTls *)tls_ptr;
    TepThreadTlsSlot *slot = pthread_getspecific(tls->key);
    slot->borrowed = 0;
}

void tep_rt_tls_destroy(void *tls_ptr) {
    TepThreadTls *tls = (TepThreadTls *)tls_ptr;
    if (!tls) return;
    TepThreadTlsSlot *cur = (TepThreadTlsSlot *)pthread_getspecific(tls->key);
    if (cur) {
        (void)pthread_setspecific(tls->key, NULL);
        tep_thread_tls_slot_destroy(cur);
    }
    (void)pthread_key_delete(tls->key);
    if (tls->init_env_drop) tls->init_env_drop(tls->init_env);
    tep_thread_free_slot(tls->init_env);
    free(tls);
}

// ---- ThreadPool and work queue ----

// Each handle can be joined OR discarded exactly once. Its owner and
// the worker exchange a state pointer. Only a join that may block needs
// a condition variable. The worker finishes using the stack waiter
// before the joiner can leave the predicate loop and destroy it.
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    int done;
} TepPoolWaiter;

static char tep_pool_finished;
static char tep_pool_dropped;

typedef struct TepPoolTask {
    TepThreadEntry entry;
    union {
        void *ptr;
        unsigned char bytes[sizeof(void *)];
    } env;
    void *ret_buf;
    size_t ret_size;
    TepDropFn ret_drop;
    _Atomic(void *) state; // NULL, one of the sentinels above, or a waiter
    struct TepPoolTask *next;
    unsigned char has_handle, small_env, separate_ret;
} TepPoolTask;

typedef struct TepPool {
    pthread_mutex_t mu;
    pthread_cond_t work_cv;
    pthread_cond_t shutdown_cv;
    pthread_t *workers;
    size_t num_threads;
    size_t workers_started;
    TepPoolTask *head;
    TepPoolTask *tail;
    size_t queued;
    size_t active;
    _Atomic int shutting_down;
    int joining;
    int joined;
} TepPool;

typedef struct TepPoolWorkerArg {
    TepPool *pool;
    TepCurrentThread *ct;
} TepPoolWorkerArg;

static void tep_pool_free_env(TepPoolTask *task) {
    if (!task->small_env) tep_thread_free_slot(task->env.ptr);
}

static void tep_pool_free_task(TepPoolTask *task) {
    if (task->separate_ret) tep_thread_free_slot(task->ret_buf);
    free(task);
}

static void tep_pool_task_destroy_with_ret(TepPoolTask *task) {
    if (task->ret_drop) task->ret_drop(task->ret_buf);
    tep_pool_free_task(task);
}

static void *tep_pool_worker(void *raw_arg) {
    TepPoolWorkerArg *arg = (TepPoolWorkerArg *)raw_arg;
    TepPool *p = arg->pool;
    TepCurrentThread *ct = arg->ct;
    free(arg);

    if (pthread_setspecific(g_tep_current_key, ct) != 0) {
        tep_current_thread_destroy(ct);
        tep_rt_panic("pool", "pthread_setspecific failed", 26);
    }
    tep_thread_set_os_name("tep-pool", 8);

    pthread_mutex_lock(&p->mu);
    for (;;) {
        while (p->head == NULL && !p->shutting_down) {
            pthread_cond_wait(&p->work_cv, &p->mu);
        }
        if (p->head == NULL && p->shutting_down) {
            pthread_mutex_unlock(&p->mu);
            break;
        }
        TepPoolTask *task = p->head;
        p->head = task->next;
        if (p->head == NULL) p->tail = NULL;
        task->next = NULL;
        p->queued -= 1;
        p->active += 1;
        pthread_mutex_unlock(&p->mu);

        void *env = task->small_env ? (void *)task->env.bytes : task->env.ptr;
        task->entry(env, task->ret_buf);
        tep_pool_free_env(task);

        if (task->has_handle) {
            // Publish the result. A late join/drop may immediately free
            // task after this exchange, so touch it only if drop was first.
            void *owner = atomic_exchange_explicit(&task->state, &tep_pool_finished,
                                                   memory_order_acq_rel);
            if (owner == &tep_pool_dropped) {
                tep_pool_task_destroy_with_ret(task);
            } else if (owner) {
                TepPoolWaiter *w = owner;
                pthread_mutex_lock(&w->mu);
                w->done = 1;
                pthread_cond_signal(&w->cv);
                pthread_mutex_unlock(&w->mu);
            }
        } else {
            free(task);
        }

        pthread_mutex_lock(&p->mu);
        // Retire this task and take the next one under one queue lock.
        p->active -= 1;
    }
    return NULL;
}

void tep_rt_pool_drop(void *pool);

void *tep_rt_pool_new(size_t num_threads) {
    tep_thread_ensure_init();
    if (num_threads == 0) num_threads = tep_rt_thread_available_parallelism();
    if (num_threads > SIZE_MAX / sizeof(pthread_t)) return NULL;

    TepPool *p = (TepPool *)calloc(1, sizeof(*p));
    if (!p) return NULL;
    p->workers = (pthread_t *)calloc(num_threads, sizeof(pthread_t));
    if (!p->workers) {
        free(p);
        return NULL;
    }
    if (pthread_mutex_init(&p->mu, NULL) != 0) {
        free(p->workers);
        free(p);
        return NULL;
    }
    if (pthread_cond_init(&p->work_cv, NULL) != 0) {
        pthread_mutex_destroy(&p->mu);
        free(p->workers);
        free(p);
        return NULL;
    }
    if (pthread_cond_init(&p->shutdown_cv, NULL) != 0) {
        pthread_cond_destroy(&p->work_cv);
        pthread_mutex_destroy(&p->mu);
        free(p->workers);
        free(p);
        return NULL;
    }

    atomic_init(&p->shutting_down, 0);
    p->num_threads = num_threads;
    for (size_t i = 0; i < num_threads; ++i) {
        TepParker *parker = tep_parker_new();
        if (!parker) goto fail;
        uint64_t tid = tep_thread_next_id();
        TepCurrentThread *ct = tep_current_thread_create(tid, parker, "tep-pool", 8, 1);
        tep_parker_release(parker);
        if (!ct) goto fail;
        if (tep_parker_registry_add(ct->tid, ct->parker) != 0) {
            tep_parker_release(ct->parker);
            free(ct->name);
            free(ct);
            goto fail;
        }
        TepPoolWorkerArg *arg = (TepPoolWorkerArg *)malloc(sizeof(*arg));
        if (!arg) {
            tep_current_thread_destroy(ct);
            goto fail;
        }
        arg->pool = p;
        arg->ct = ct;
        if (pthread_create(&p->workers[i], NULL, tep_pool_worker, arg) != 0) {
            tep_current_thread_destroy(ct);
            free(arg);
            goto fail;
        }
        p->workers_started += 1;
    }
    return p;

fail:
    tep_rt_pool_drop(p);
    return NULL;
}

static int tep_pool_enqueue(TepPool *p, TepThreadEntry entry,
                            const void *env_src, size_t env_size, size_t env_align,
                            size_t ret_size, size_t ret_align, TepDropFn ret_drop,
                            int has_handle, void **out_handle) {
    if (!p || !entry) return EINVAL;
    if (env_size > 0 && !env_src) return EINVAL;
    if (has_handle) {
        if (!out_handle) return EINVAL;
        *out_handle = NULL;
    }

    // Preserve the closed-pool error before doing any allocation. The
    // second test under the queue mutex orders publication vs shutdown.
    if (atomic_load_explicit(&p->shutting_down, memory_order_acquire)) return ESHUTDOWN;

    // Results live exactly as long as their task. Captures may die much
    // earlier, so only inline those that fit in the existing pointer slot.
    int separate = ret_align > _Alignof(TepPoolTask);
    size_t tail = separate ? 0 : ret_size;
    if (tail > SIZE_MAX - sizeof(TepPoolTask)) return ENOMEM;
    TepPoolTask *task = calloc(1, sizeof(*task) + tail);
    if (!task) return ENOMEM;

    int rc;
    task->small_env = env_size > 0 && env_size <= sizeof(task->env.bytes)
                      && env_align <= _Alignof(void *);
    if (task->small_env) {
        memcpy(task->env.bytes, env_src, env_size);
    } else {
        rc = tep_thread_alloc_slot(env_size, env_align, &task->env.ptr);
        if (rc) {
            free(task);
            return rc;
        }
        if (env_size) memcpy(task->env.ptr, env_src, env_size);
    }

    task->separate_ret = separate;
    if (separate) {
        rc = tep_thread_alloc_slot(ret_size, ret_align, &task->ret_buf);
        if (rc) {
            tep_pool_free_env(task);
            free(task);
            return rc;
        }
        if (ret_size) memset(task->ret_buf, 0, ret_size);
    } else {
        task->ret_buf = ret_size ? (void *)(task + 1) : &tep_thread_zst_storage;
    }

    atomic_init(&task->state, NULL);
    task->entry = entry;
    task->ret_size = ret_size;
    task->ret_drop = ret_drop;
    task->has_handle = has_handle;

    pthread_mutex_lock(&p->mu);
    if (p->shutting_down) {
        pthread_mutex_unlock(&p->mu);
        tep_pool_free_env(task);
        tep_pool_free_task(task);
        return ESHUTDOWN;
    }
    if (p->tail) p->tail->next = task;
    else p->head = task;
    p->tail = task;
    p->queued += 1;
    if (has_handle) *out_handle = task;
    pthread_cond_signal(&p->work_cv);
    pthread_mutex_unlock(&p->mu);
    return 0;
}

int tep_rt_pool_execute(void *pool, TepThreadEntry entry,
                        const void *env_src, size_t env_size, size_t env_align,
                        TepDropFn env_drop) {
    (void)env_drop;
    return tep_pool_enqueue((TepPool *)pool, entry, env_src, env_size, env_align,
                            0, 1, NULL, 0, NULL);
}

int tep_rt_pool_submit(void *pool, TepThreadEntry entry,
                       const void *env_src, size_t env_size, size_t env_align,
                       TepDropFn env_drop,
                       size_t ret_size, size_t ret_align, TepDropFn ret_drop,
                       void **out_handle) {
    (void)env_drop;
    return tep_pool_enqueue((TepPool *)pool, entry, env_src, env_size, env_align,
                            ret_size, ret_align, ret_drop, 1, out_handle);
}

void tep_rt_pool_task_join(void *handle, void *out_ret) {
    TepPoolTask *task = (TepPoolTask *)handle;
    if (!task) return;
    if (atomic_load_explicit(&task->state, memory_order_acquire) != &tep_pool_finished) {
        TepPoolWaiter waiter = { PTHREAD_MUTEX_INITIALIZER, PTHREAD_COND_INITIALIZER, 0 };
        void *expected = NULL;
        if (atomic_compare_exchange_strong_explicit(&task->state, &expected, &waiter,
                                                    memory_order_acq_rel, memory_order_acquire)) {
            pthread_mutex_lock(&waiter.mu);
            while (!waiter.done) pthread_cond_wait(&waiter.cv, &waiter.mu);
            pthread_mutex_unlock(&waiter.mu);
        }
        pthread_cond_destroy(&waiter.cv);
        pthread_mutex_destroy(&waiter.mu);
    }
    if (task->ret_size > 0 && out_ret) memcpy(out_ret, task->ret_buf, task->ret_size);
    tep_pool_free_task(task);
}

void tep_rt_pool_task_drop(void *handle) {
    TepPoolTask *task = (TepPoolTask *)handle;
    if (!task) return;
    if (atomic_exchange_explicit(&task->state, &tep_pool_dropped,
                                 memory_order_acq_rel) == &tep_pool_finished) {
        tep_pool_task_destroy_with_ret(task);
    }
}

size_t tep_rt_pool_active(void *pool) {
    TepPool *p = (TepPool *)pool;
    if (!p) return 0;
    pthread_mutex_lock(&p->mu);
    size_t n = p->active;
    pthread_mutex_unlock(&p->mu);
    return n;
}

size_t tep_rt_pool_queued(void *pool) {
    TepPool *p = (TepPool *)pool;
    if (!p) return 0;
    pthread_mutex_lock(&p->mu);
    size_t n = p->queued;
    pthread_mutex_unlock(&p->mu);
    return n;
}

size_t tep_rt_pool_threads(void *pool) {
    TepPool *p = (TepPool *)pool;
    return p ? p->num_threads : 0;
}

void tep_rt_pool_shutdown(void *pool) {
    TepPool *p = (TepPool *)pool;
    if (!p) return;
    pthread_mutex_lock(&p->mu);
    p->shutting_down = 1;
    pthread_cond_broadcast(&p->work_cv);
    if (p->joined) {
        pthread_mutex_unlock(&p->mu);
        return;
    }
    if (p->joining) {
        while (!p->joined) {
            pthread_cond_wait(&p->shutdown_cv, &p->mu);
        }
        pthread_mutex_unlock(&p->mu);
        return;
    }
    p->joining = 1;
    size_t count = p->workers_started;
    pthread_mutex_unlock(&p->mu);

    for (size_t i = 0; i < count; ++i) {
        (void)pthread_join(p->workers[i], NULL);
    }

    pthread_mutex_lock(&p->mu);
    p->joined = 1;
    p->joining = 0;
    pthread_cond_broadcast(&p->shutdown_cv);
    pthread_mutex_unlock(&p->mu);
}

void tep_rt_pool_drop(void *pool) {
    TepPool *p = (TepPool *)pool;
    if (!p) return;
    tep_rt_pool_shutdown(p);
    pthread_cond_destroy(&p->shutdown_cv);
    pthread_cond_destroy(&p->work_cv);
    pthread_mutex_destroy(&p->mu);
    free(p->workers);
    free(p);
}
