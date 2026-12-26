// Work-stealing parallel runtime (`std.par`): configurable pools, fork-join,
// parallel range/chunk execution, and parallel stable merge sort.
// Zero dependencies on async runtime (`tep_rt_async_*`) or `thread.inc`.

#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif

#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef void (*TepParRangeFn)(void *env, size_t start, size_t end);
typedef void (*TepParChunkFn)(void *env, size_t chunk_idx);
typedef void (*TepParJoinFn)(void *env, void *out);
typedef int (*TepParLessFn)(const void *a, const void *b, void *env);

typedef void (*TepParTaskRunFn)(void *arg);

typedef struct TepParTask {
    TepParTaskRunFn run;
    void *arg;
    _Atomic int done;
    struct TepParTask *next;
} TepParTask;

typedef struct TepParDeque {
    pthread_mutex_t mu;
    struct TepParPool *pool;
    TepParTask *small[2];
    TepParTask **buf;
    size_t cap;
    size_t head;
    size_t tail;
} TepParDeque;

typedef struct TepParPool {
    pthread_mutex_t mu;
    pthread_cond_t work_cv;
    pthread_cond_t wait_cv;
    pthread_t *workers;
    TepParDeque *deques;
    size_t num_threads;
    size_t workers_started;
    TepParTask *inj_head;
    TepParTask *inj_tail;
    _Atomic size_t inj_len;
    _Atomic size_t queued;
    _Atomic size_t idle_workers;
    _Atomic size_t waiters;
    _Atomic int shutting_down;
    int joined;
} TepParPool;

static _Alignas(max_align_t) unsigned char tep_par_zst_storage;

static pthread_mutex_t g_tep_par_global_mu = PTHREAD_MUTEX_INITIALIZER;
static _Atomic(TepParPool *) g_tep_par_global_pool = NULL;
static int g_tep_par_atexit_registered = 0;
static int g_tep_par_process_exiting = 0;

static _Thread_local TepParPool *g_tep_par_active_pool = NULL;
static _Thread_local TepParPool *g_tep_par_worker_pool = NULL;
static _Thread_local size_t g_tep_par_worker_index = 0;
static _Thread_local int g_tep_par_is_worker = 0;

static const size_t TEP_PAR_DEFAULT_MAX_THREADS = 64;
static const size_t TEP_PAR_EXPLICIT_MAX_THREADS = 1024;
static const size_t TEP_PAR_SORT_INSERT_THRESHOLD = 32;
static const size_t TEP_PAR_SORT_PAR_THRESHOLD = 256;

static size_t tep_par_default_threads(void) {
    long n = tep_online_cpus();
    if (n <= 0) return 1;
    size_t count = (size_t)n;
    if (count > TEP_PAR_DEFAULT_MAX_THREADS) count = TEP_PAR_DEFAULT_MAX_THREADS;
    return count;
}

static size_t tep_par_norm_align(size_t align) {
    size_t a = align < sizeof(void *) ? sizeof(void *) : align;
    if ((a & (a - 1)) != 0) {
        size_t p = sizeof(void *);
        while (p < a) {
            if (p > SIZE_MAX / 2) return 0;
            p *= 2;
        }
        a = p;
    }
    return a;
}

void *tep_rt_par_alloc(size_t count, size_t stride, size_t align) {
    if (count == 0 || stride == 0) return &tep_par_zst_storage;
    if (count > SIZE_MAX / stride) return NULL;
    size_t bytes = count * stride;
    size_t a = tep_par_norm_align(align);
    if (a == 0) return NULL;
    void *ptr = NULL;
    if (posix_memalign(&ptr, a, bytes) != 0) return NULL;
    memset(ptr, 0, bytes);
    return ptr;
}

void tep_rt_par_free(void *ptr) {
    if (ptr != NULL && ptr != &tep_par_zst_storage) free(ptr);
}

static int tep_par_deque_init(TepParDeque *d) {
    if (pthread_mutex_init(&d->mu, NULL) != 0) return -1;
    d->buf = d->small;
    d->cap = sizeof(d->small) / sizeof(*d->small);
    d->head = 0;
    d->tail = 0;
    return 0;
}

static void tep_par_deque_destroy(TepParDeque *d) {
    if (d->buf != d->small) free(d->buf);
    d->buf = NULL;
    d->cap = 0;
    d->head = 0;
    d->tail = 0;
    pthread_mutex_destroy(&d->mu);
}

// Caller holds d->mu. Returns 0 on success, -1 on OOM.
static int tep_par_deque_grow_locked(TepParDeque *d) {
    if (d->cap > SIZE_MAX / 2) return -1;
    size_t new_cap = d->cap * 2;
    TepParTask **nb = (TepParTask **)calloc(new_cap, sizeof(TepParTask *));
    if (!nb) return -1;
    size_t len = d->tail - d->head;
    for (size_t i = 0; i < len; ++i) {
        nb[i] = d->buf[(d->head + i) & (d->cap - 1)];
    }
    if (d->buf != d->small) free(d->buf);
    d->buf = nb;
    d->cap = new_cap;
    d->head = 0;
    d->tail = len;
    return 0;
}

static int tep_par_deque_push_back(TepParPool *p, size_t idx, TepParTask *task) {
    TepParDeque *d = &p->deques[idx];
    pthread_mutex_lock(&d->mu);
    if (d->tail - d->head == d->cap) {
        if (tep_par_deque_grow_locked(d) != 0) {
            pthread_mutex_unlock(&d->mu);
            return -1;
        }
    }
    d->buf[d->tail & (d->cap - 1)] = task;
    d->tail += 1;
    // Increment queued before unlocking so a thief cannot decrement below 0.
    atomic_fetch_add_explicit(&p->queued, 1, memory_order_seq_cst);
    pthread_mutex_unlock(&d->mu);
    return 0;
}

static TepParTask *tep_par_deque_pop_back(TepParPool *p, size_t idx) {
    TepParDeque *d = &p->deques[idx];
    pthread_mutex_lock(&d->mu);
    if (d->tail == d->head) {
        pthread_mutex_unlock(&d->mu);
        return NULL;
    }
    d->tail -= 1;
    TepParTask *task = d->buf[d->tail & (d->cap - 1)];
    pthread_mutex_unlock(&d->mu);
    atomic_fetch_sub_explicit(&p->queued, 1, memory_order_seq_cst);
    return task;
}

static TepParTask *tep_par_deque_steal_front(TepParPool *p, size_t idx) {
    TepParDeque *d = &p->deques[idx];
    pthread_mutex_lock(&d->mu);
    if (d->tail == d->head) {
        pthread_mutex_unlock(&d->mu);
        return NULL;
    }
    TepParTask *task = d->buf[d->head & (d->cap - 1)];
    d->head += 1;
    pthread_mutex_unlock(&d->mu);
    atomic_fetch_sub_explicit(&p->queued, 1, memory_order_seq_cst);
    return task;
}

static void tep_par_wake_one(TepParPool *p) {
    size_t idle = atomic_load_explicit(&p->idle_workers, memory_order_seq_cst);
    size_t waiting = atomic_load_explicit(&p->waiters, memory_order_seq_cst);
    if (idle > 0 || waiting > 0) {
        pthread_mutex_lock(&p->mu);
        if (idle > 0) pthread_cond_signal(&p->work_cv);
        if (waiting > 0) pthread_cond_broadcast(&p->wait_cv);
        pthread_mutex_unlock(&p->mu);
    }
}

static int tep_par_is_pool_worker(const TepParPool *p, size_t *out_idx) {
    if (g_tep_par_is_worker && g_tep_par_worker_pool == p) {
        if (out_idx) *out_idx = g_tep_par_worker_index;
        return 1;
    }
    return 0;
}

static int tep_par_push_task(TepParPool *p, TepParTask *task) {
    size_t wi = 0;
    if (tep_par_is_pool_worker(p, &wi)) {
        if (tep_par_deque_push_back(p, wi, task) == 0) {
            tep_par_wake_one(p);
            return 0;
        }
        // Fallback to injector if local deque failed to grow.
    }
    pthread_mutex_lock(&p->mu);
    if (atomic_load_explicit(&p->shutting_down, memory_order_acquire)) {
        pthread_mutex_unlock(&p->mu);
        return -1;
    }
    task->next = NULL;
    if (p->inj_tail) {
        p->inj_tail->next = task;
    } else {
        p->inj_head = task;
    }
    p->inj_tail = task;
    atomic_fetch_add_explicit(&p->inj_len, 1, memory_order_release);
    atomic_fetch_add_explicit(&p->queued, 1, memory_order_seq_cst);
    pthread_cond_signal(&p->work_cv);
    if (atomic_load_explicit(&p->waiters, memory_order_seq_cst) > 0) {
        pthread_cond_broadcast(&p->wait_cv);
    }
    pthread_mutex_unlock(&p->mu);
    return 0;
}

static TepParTask *tep_par_pop_injector(TepParPool *p) {
    if (atomic_load_explicit(&p->inj_len, memory_order_acquire) == 0) return NULL;
    pthread_mutex_lock(&p->mu);
    TepParTask *task = p->inj_head;
    if (task) {
        p->inj_head = task->next;
        if (!p->inj_head) p->inj_tail = NULL;
        task->next = NULL;
        atomic_fetch_sub_explicit(&p->inj_len, 1, memory_order_release);
        pthread_mutex_unlock(&p->mu);
        atomic_fetch_sub_explicit(&p->queued, 1, memory_order_seq_cst);
        return task;
    }
    pthread_mutex_unlock(&p->mu);
    return NULL;
}

static TepParTask *tep_par_try_get_task(TepParPool *p, int has_wi, size_t wi, size_t steal_seed) {
    // Avoid locking every empty deque. A missed concurrent submission
    // is rechecked under p->mu before parking, as for a failed steal.
    if (atomic_load_explicit(&p->queued, memory_order_acquire) == 0) return NULL;
    if (has_wi) {
        TepParTask *t = tep_par_deque_pop_back(p, wi);
        if (t) return t;
    }
    TepParTask *inj = tep_par_pop_injector(p);
    if (inj) return inj;
    size_t n = p->num_threads;
    if (n == 0) return NULL;
    size_t start = has_wi ? ((wi + 1 + steal_seed) % n) : (steal_seed % n);
    for (size_t k = 0; k < n; ++k) {
        size_t victim = (start + k) % n;
        if (has_wi && victim == wi) continue;
        TepParTask *stolen = tep_par_deque_steal_front(p, victim);
        if (stolen) return stolen;
    }
    return NULL;
}

static void tep_par_exec_task(TepParPool *p, TepParTask *task) {
    TepParPool *prev_active = g_tep_par_active_pool;
    g_tep_par_active_pool = p;
    task->run(task->arg);
    g_tep_par_active_pool = prev_active;

    pthread_mutex_lock(&p->mu);
    atomic_store_explicit(&task->done, 1, memory_order_release);
    if (atomic_load_explicit(&p->waiters, memory_order_relaxed))
        pthread_cond_broadcast(&p->wait_cv);
    pthread_mutex_unlock(&p->mu);
}

static void *tep_par_worker(void *raw_arg) {
    TepParDeque *local = raw_arg;
    TepParPool *p = local->pool;
    size_t wi = (size_t)(local - p->deques);

    g_tep_par_active_pool = p;
    g_tep_par_worker_pool = p;
    g_tep_par_worker_index = wi;
    g_tep_par_is_worker = 1;

    size_t seed = wi;
    for (;;) {
        TepParTask *task = tep_par_try_get_task(p, 1, wi, seed++);
        if (task) {
            if (atomic_load_explicit(&p->queued, memory_order_relaxed) > 0) {
                tep_par_wake_one(p);
            }
            tep_par_exec_task(p, task);
            continue;
        }
        pthread_mutex_lock(&p->mu);
        atomic_fetch_add_explicit(&p->idle_workers, 1, memory_order_seq_cst);
        if (atomic_load_explicit(&p->queued, memory_order_seq_cst) == 0 &&
            !atomic_load_explicit(&p->shutting_down, memory_order_acquire)) {
            pthread_cond_wait(&p->work_cv, &p->mu);
        }
        atomic_fetch_sub_explicit(&p->idle_workers, 1, memory_order_seq_cst);
        int stop = atomic_load_explicit(&p->shutting_down, memory_order_acquire) &&
                   atomic_load_explicit(&p->queued, memory_order_seq_cst) == 0;
        pthread_mutex_unlock(&p->mu);
        if (stop) break;
    }

    // Drain any residual work before exit.
    for (;;) {
        TepParTask *task = tep_par_try_get_task(p, 1, wi, seed++);
        if (!task) break;
        tep_par_exec_task(p, task);
    }

    g_tep_par_is_worker = 0;
    g_tep_par_worker_pool = NULL;
    g_tep_par_worker_index = 0;
    g_tep_par_active_pool = NULL;
    return NULL;
}

void tep_rt_par_pool_shutdown(void *pool_ptr) {
    TepParPool *p = (TepParPool *)pool_ptr;
    if (!p) return;

    // Avoid self-join deadlock if shutdown is somehow triggered from a worker.
    if (tep_par_is_pool_worker(p, NULL)) {
        pthread_mutex_lock(&p->mu);
        atomic_store_explicit(&p->shutting_down, 1, memory_order_release);
        pthread_cond_broadcast(&p->work_cv);
        pthread_cond_broadcast(&p->wait_cv);
        pthread_mutex_unlock(&p->mu);
        return;
    }

    pthread_mutex_lock(&p->mu);
    if (p->joined) {
        pthread_mutex_unlock(&p->mu);
        return;
    }
    atomic_store_explicit(&p->shutting_down, 1, memory_order_release);
    p->joined = 1;
    pthread_cond_broadcast(&p->work_cv);
    pthread_cond_broadcast(&p->wait_cv);
    size_t started = p->workers_started;
    pthread_mutex_unlock(&p->mu);

    for (size_t i = 0; i < started; ++i) {
        (void)pthread_join(p->workers[i], NULL);
    }
}

void tep_rt_par_pool_drop(void *pool_ptr) {
    TepParPool *p = (TepParPool *)pool_ptr;
    if (!p) return;
    tep_rt_par_pool_shutdown(p);
    if (p->deques) {
        for (size_t i = 0; i < p->num_threads; ++i) {
            tep_par_deque_destroy(&p->deques[i]);
        }
        free(p->deques);
    }
    free(p->workers);
    pthread_cond_destroy(&p->wait_cv);
    pthread_cond_destroy(&p->work_cv);
    pthread_mutex_destroy(&p->mu);
    free(p);
}

static TepParPool *tep_par_pool_create(size_t num_threads, int *out_err) {
    if (out_err) *out_err = 0;
    if (num_threads == 0) num_threads = tep_par_default_threads();
    if (num_threads > TEP_PAR_EXPLICIT_MAX_THREADS) {
        if (out_err) *out_err = EINVAL;
        return NULL;
    }

    TepParPool *p = (TepParPool *)calloc(1, sizeof(*p));
    if (!p) {
        if (out_err) *out_err = ENOMEM;
        return NULL;
    }
    atomic_init(&p->inj_len, 0);
    atomic_init(&p->queued, 0);
    atomic_init(&p->idle_workers, 0);
    atomic_init(&p->waiters, 0);
    atomic_init(&p->shutting_down, 0);
    p->num_threads = num_threads;

    if (pthread_mutex_init(&p->mu, NULL) != 0) {
        if (out_err) *out_err = errno ? errno : ENOMEM;
        free(p);
        return NULL;
    }
    if (pthread_cond_init(&p->work_cv, NULL) != 0) {
        if (out_err) *out_err = errno ? errno : ENOMEM;
        pthread_mutex_destroy(&p->mu);
        free(p);
        return NULL;
    }
    if (pthread_cond_init(&p->wait_cv, NULL) != 0) {
        if (out_err) *out_err = errno ? errno : ENOMEM;
        pthread_cond_destroy(&p->work_cv);
        pthread_mutex_destroy(&p->mu);
        free(p);
        return NULL;
    }

    p->workers = (pthread_t *)calloc(num_threads, sizeof(pthread_t));
    p->deques = (TepParDeque *)calloc(num_threads, sizeof(TepParDeque));
    if (!p->workers || !p->deques) {
        if (out_err) *out_err = ENOMEM;
        free(p->deques);
        free(p->workers);
        pthread_cond_destroy(&p->wait_cv);
        pthread_cond_destroy(&p->work_cv);
        pthread_mutex_destroy(&p->mu);
        free(p);
        return NULL;
    }

    size_t deques_ready = 0;
    for (; deques_ready < num_threads; ++deques_ready) {
        if (tep_par_deque_init(&p->deques[deques_ready]) != 0) {
            if (out_err) *out_err = ENOMEM;
            for (size_t j = 0; j < deques_ready; ++j) tep_par_deque_destroy(&p->deques[j]);
            free(p->deques);
            free(p->workers);
            pthread_cond_destroy(&p->wait_cv);
            pthread_cond_destroy(&p->work_cv);
            pthread_mutex_destroy(&p->mu);
            free(p);
            return NULL;
        }
    }

    for (size_t i = 0; i < num_threads; ++i) {
        // The deque array stays at a fixed address until all workers join.
        p->deques[i].pool = p;
        int rc = pthread_create(&p->workers[i], NULL, tep_par_worker, &p->deques[i]);
        if (rc != 0) {
            if (out_err) *out_err = rc;
            tep_rt_par_pool_drop(p);
            return NULL;
        }
        p->workers_started = i + 1;
    }

    return p;
}

int tep_rt_par_pool_new(size_t num_threads, void **out_pool) {
    if (!out_pool) return EINVAL;
    *out_pool = NULL;
    int err = 0;
    TepParPool *p = tep_par_pool_create(num_threads, &err);
    if (!p) return err ? err : ENOMEM;
    *out_pool = p;
    return 0;
}

size_t tep_rt_par_pool_threads(void *pool_ptr) {
    TepParPool *p = (TepParPool *)pool_ptr;
    return p ? p->num_threads : 0;
}

static void tep_par_global_atexit(void) {
    pthread_mutex_lock(&g_tep_par_global_mu);
    g_tep_par_process_exiting = 1;
    TepParPool *p = atomic_exchange_explicit(&g_tep_par_global_pool, NULL, memory_order_acq_rel);
    pthread_mutex_unlock(&g_tep_par_global_mu);
    if (p) tep_rt_par_pool_drop(p);
}

static TepParPool *tep_par_get_global_pool(void) {
    TepParPool *p = atomic_load_explicit(&g_tep_par_global_pool, memory_order_acquire);
    if (p) return p;

    pthread_mutex_lock(&g_tep_par_global_mu);
    p = atomic_load_explicit(&g_tep_par_global_pool, memory_order_relaxed);
    if (!p && !g_tep_par_process_exiting) {
        int err = 0;
        p = tep_par_pool_create(0, &err);
        if (p) {
            if (!g_tep_par_atexit_registered) {
                (void)atexit(tep_par_global_atexit);
                g_tep_par_atexit_registered = 1;
            }
            atomic_store_explicit(&g_tep_par_global_pool, p, memory_order_release);
        }
    }
    pthread_mutex_unlock(&g_tep_par_global_mu);
    return p;
}

static TepParPool *tep_par_resolve_pool(void *pool_ptr) {
    TepParPool *p = (TepParPool *)pool_ptr;
    if (!p) p = g_tep_par_active_pool;
    if (!p) p = tep_par_get_global_pool();
    if (!p || atomic_load_explicit(&p->shutting_down, memory_order_acquire)) return NULL;
    return p;
}

size_t tep_rt_par_chunk_count(void *pool_ptr, size_t len) {
    if (len == 0) return 0;
    TepParPool *p = tep_par_resolve_pool(pool_ptr);
    if (!p || p->num_threads <= 1 || len == 1) return 1;
    size_t target = p->num_threads <= SIZE_MAX / 4 ? p->num_threads * 4 : len;
    return len < target ? len : target;
}

void tep_rt_par_install(void *pool_ptr, void *env, TepParJoinFn fn, void *out) {
    TepParPool *p = (TepParPool *)pool_ptr;
    TepParPool *prev_active = g_tep_par_active_pool;
    TepParPool *prev_worker_pool = g_tep_par_worker_pool;
    size_t prev_worker_idx = g_tep_par_worker_index;
    int prev_is_worker = g_tep_par_is_worker;

    if (p && !atomic_load_explicit(&p->shutting_down, memory_order_acquire)) {
        g_tep_par_active_pool = p;
        if (prev_worker_pool != p) {
            g_tep_par_is_worker = 0;
            g_tep_par_worker_pool = NULL;
            g_tep_par_worker_index = 0;
        }
    }
    fn(env, out);
    g_tep_par_active_pool = prev_active;
    g_tep_par_worker_pool = prev_worker_pool;
    g_tep_par_worker_index = prev_worker_idx;
    g_tep_par_is_worker = prev_is_worker;
}

typedef struct TepParJoinArg {
    TepParJoinFn fn;
    void *env;
    void *out;
} TepParJoinArg;

static void tep_par_join_task_run(void *raw) {
    TepParJoinArg *a = (TepParJoinArg *)raw;
    a->fn(a->env, a->out);
}

void tep_rt_par_join(void *pool_ptr, void *env_a, TepParJoinFn fn_a, void *out_a,
                     void *env_b, TepParJoinFn fn_b, void *out_b) {
    TepParPool *p = tep_par_resolve_pool(pool_ptr);
    if (!p || p->num_threads <= 1) {
        fn_a(env_a, out_a);
        fn_b(env_b, out_b);
        return;
    }

    TepParJoinArg arg_b = { fn_b, env_b, out_b };
    TepParTask task_b;
    task_b.run = tep_par_join_task_run;
    task_b.arg = &arg_b;
    atomic_init(&task_b.done, 0);
    task_b.next = NULL;

    if (tep_par_push_task(p, &task_b) != 0) {
        fn_a(env_a, out_a);
        fn_b(env_b, out_b);
        return;
    }

    TepParPool *prev_active = g_tep_par_active_pool;
    g_tep_par_active_pool = p;
    fn_a(env_a, out_a);
    g_tep_par_active_pool = prev_active;

    size_t wi = 0;
    int has_wi = tep_par_is_pool_worker(p, &wi);
    size_t seed = has_wi ? wi : 0;

    while (!atomic_load_explicit(&task_b.done, memory_order_acquire)) {
        TepParTask *work = tep_par_try_get_task(p, has_wi, wi, seed++);
        if (work) {
            tep_par_exec_task(p, work);
            continue;
        }
        pthread_mutex_lock(&p->mu);
        atomic_fetch_add_explicit(&p->waiters, 1, memory_order_seq_cst);
        if (!atomic_load_explicit(&task_b.done, memory_order_acquire) &&
            atomic_load_explicit(&p->queued, memory_order_seq_cst) == 0 &&
            !atomic_load_explicit(&p->shutting_down, memory_order_acquire)) {
            pthread_cond_wait(&p->wait_cv, &p->mu);
        }
        atomic_fetch_sub_explicit(&p->waiters, 1, memory_order_seq_cst);
        pthread_mutex_unlock(&p->mu);
    }
}

typedef struct TepParRangeCtx {
    TepParPool *pool;
    size_t start;
    size_t end;
    size_t min_chunk;
    void *env;
    TepParRangeFn body;
} TepParRangeCtx;

static void tep_par_range_split(void *raw, void *unused_out) {
    (void)unused_out;
    TepParRangeCtx *ctx = (TepParRangeCtx *)raw;
    size_t len = ctx->end - ctx->start;
    if (len <= ctx->min_chunk) {
        ctx->body(ctx->env, ctx->start, ctx->end);
        return;
    }
    size_t mid = ctx->start + len / 2;
    TepParRangeCtx left = *ctx;
    left.end = mid;
    TepParRangeCtx right = *ctx;
    right.start = mid;
    tep_rt_par_join(ctx->pool, &left, tep_par_range_split, NULL,
                    &right, tep_par_range_split, NULL);
}

void tep_rt_par_for_range(void *pool_ptr, size_t start, size_t end, size_t min_chunk,
                          void *env, TepParRangeFn body) {
    if (start >= end || !body) return;
    TepParPool *p = tep_par_resolve_pool(pool_ptr);
    if (!p || p->num_threads <= 1) {
        body(env, start, end);
        return;
    }
    size_t len = end - start;
    if (min_chunk == 0) {
        size_t target = p->num_threads <= SIZE_MAX / 4 ? p->num_threads * 4 : len;
        min_chunk = len / target;
        if (min_chunk == 0) min_chunk = 1;
    }
    TepParRangeCtx ctx = { p, start, end, min_chunk, env, body };
    tep_par_range_split(&ctx, NULL);
}

// A chunk index fixes both the input slice and result position. Issue
// at most one runner per worker, dynamically claiming contiguous batches
// so that tiny chunks do not each need a task, queue lock and join.
typedef struct {
    _Atomic size_t next;
    size_t batches;
    size_t grain;
    size_t count;
    void *env;
    TepParChunkFn body;
} TepParChunks;

typedef struct {
    TepParPool *pool;
    TepParChunks *chunks;
    size_t workers;
} TepParRunner;

static void tep_par_chunks_run(void *raw, void *unused) {
    (void)unused;
    TepParRunner *runner = raw;
    if (runner->workers > 1) {
        size_t half = runner->workers / 2;
        TepParRunner left = *runner, right = *runner;
        left.workers = half;
        right.workers -= half;
        tep_rt_par_join(runner->pool, &left, tep_par_chunks_run, NULL,
                        &right, tep_par_chunks_run, NULL);
        return;
    }
    TepParChunks *chunks = runner->chunks;
    for (;;) {
        // The ticket only partitions work. Publication and completion
        // remain ordered by the queue locks and the join release/acquire.
        size_t batch = atomic_fetch_add_explicit(&chunks->next, 1, memory_order_relaxed);
        if (batch >= chunks->batches) return;
        size_t start = batch * chunks->grain;
        size_t left = chunks->count - start;
        size_t end = left <= chunks->grain ? chunks->count : start + chunks->grain;
        for (size_t i = start; i < end; ++i) chunks->body(chunks->env, i);
    }
}

void tep_rt_par_for_chunks(void *pool_ptr, size_t num_chunks, void *env, TepParChunkFn body) {
    if (num_chunks == 0 || !body) return;
    TepParPool *p = tep_par_resolve_pool(pool_ptr);
    if (!p || p->num_threads <= 1 || num_chunks == 1) {
        for (size_t i = 0; i < num_chunks; ++i) {
            body(env, i);
        }
        return;
    }
    size_t workers = num_chunks < p->num_threads ? num_chunks : p->num_threads;
    // ceil divisions avoid overflow, even when num_chunks == SIZE_MAX.
    // Each runner claims at most 32*workers batches plus one end ticket.
    size_t grain = 1 + (num_chunks - 1) / (32 * workers);
    size_t batches = 1 + (num_chunks - 1) / grain;
    TepParChunks chunks = { 0, batches, grain, num_chunks, env, body };
    TepParRunner runner = { p, &chunks, workers };
    tep_par_chunks_run(&runner, NULL);
}

// ---- Parallel stable merge sort ----

static void tep_par_insertion_sort(unsigned char *buf, unsigned char *tmp,
                                   size_t len, size_t elem_size,
                                   TepParLessFn less_fn, void *env) {
    for (size_t i = 1; i < len; ++i) {
        unsigned char *cur = buf + i * elem_size;
        unsigned char *prev = cur - elem_size;
        if (!less_fn(cur, prev, env)) continue;
        memcpy(tmp, cur, elem_size);
        size_t j = i;
        while (j > 0 && less_fn(tmp, buf + (j - 1) * elem_size, env)) {
            memcpy(buf + j * elem_size, buf + (j - 1) * elem_size, elem_size);
            j -= 1;
        }
        memcpy(buf + j * elem_size, tmp, elem_size);
    }
}

typedef struct TepParSortCtx {
    TepParPool *pool;
    unsigned char *buf;
    unsigned char *scratch;
    size_t len;
    size_t elem_size;
    TepParLessFn less_fn;
    void *env;
    size_t depth;
} TepParSortCtx;

static void tep_par_mergesort_rec(void *raw, void *unused_out) {
    (void)unused_out;
    TepParSortCtx *ctx = (TepParSortCtx *)raw;
    size_t len = ctx->len;
    size_t es = ctx->elem_size;
    unsigned char *buf = ctx->buf;
    unsigned char *scratch = ctx->scratch;

    if (len <= 1) return;
    if (len <= TEP_PAR_SORT_INSERT_THRESHOLD) {
        tep_par_insertion_sort(buf, scratch, len, es, ctx->less_fn, ctx->env);
        return;
    }

    size_t mid = len / 2;
    TepParSortCtx left = *ctx;
    left.len = mid;
    left.depth = ctx->depth > 0 ? ctx->depth - 1 : 0;

    TepParSortCtx right = *ctx;
    right.buf = buf + mid * es;
    right.scratch = scratch + mid * es;
    right.len = len - mid;
    right.depth = ctx->depth > 0 ? ctx->depth - 1 : 0;

    if (ctx->pool && ctx->depth > 0 && len >= TEP_PAR_SORT_PAR_THRESHOLD) {
        tep_rt_par_join(ctx->pool, &left, tep_par_mergesort_rec, NULL,
                        &right, tep_par_mergesort_rec, NULL);
    } else {
        tep_par_mergesort_rec(&left, NULL);
        tep_par_mergesort_rec(&right, NULL);
    }

    if (!ctx->less_fn(buf + mid * es, buf + (mid - 1) * es, ctx->env)) {
        return;
    }

    size_t i = 0;
    size_t j = mid;
    size_t k = 0;
    while (i < mid && j < len) {
        unsigned char *a = buf + i * es;
        unsigned char *b = buf + j * es;
        if (!ctx->less_fn(b, a, ctx->env)) {
            memcpy(scratch + k * es, a, es);
            i += 1;
        } else {
            memcpy(scratch + k * es, b, es);
            j += 1;
        }
        k += 1;
    }
    if (i < mid) {
        memcpy(scratch + k * es, buf + i * es, (mid - i) * es);
    } else if (j < len) {
        memcpy(scratch + k * es, buf + j * es, (len - j) * es);
    }
    memcpy(buf, scratch, len * es);
}

void tep_rt_par_sort(void *pool_ptr, void *data, size_t len, size_t elem_size,
                     size_t elem_align, TepParLessFn less_fn, void *env) {
    if (!data || !less_fn || len <= 1 || elem_size == 0) return;
    if (len > SIZE_MAX / elem_size) {
        fputs("panic at std.par.sort: buffer size overflow\n", stderr);
        abort();
    }
    size_t a = tep_par_norm_align(elem_align);
    if (a == 0) {
        fputs("panic at std.par.sort: invalid alignment\n", stderr);
        abort();
    }
    unsigned char *scratch = NULL;
    if (posix_memalign((void **)&scratch, a, len * elem_size) != 0 || !scratch) {
        fputs("panic at std.par.sort: allocation failed\n", stderr);
        abort();
    }

    TepParPool *p = tep_par_resolve_pool(pool_ptr);
    size_t depth = 0;
    if (p && p->num_threads > 1) {
        size_t t = p->num_threads;
        while (t > 1) {
            t /= 2;
            depth += 1;
        }
        depth += 2;
    }

    TepParSortCtx ctx = {
        p, (unsigned char *)data, scratch, len, elem_size, less_fn, env, depth
    };
    tep_par_mergesort_rec(&ctx, NULL);
    free(scratch);
}

// Equal primitive integer keys have identical bits. Partition in place,
// then hand disjoint slices to the adaptive integer sorter. This path is
// never used for user comparators or for records with a stability payload.
typedef struct {
    TepParPool *pool;
    TepBuffer view;
    size_t workers;
    size_t stride;
    unsigned is_signed;
    void (*sort)(TepBuffer *, unsigned);
    size_t (*split)(unsigned char *, size_t, unsigned);
} TepParIntSort;

enum { TEP_PAR_INT_GRAIN = 16384 };

static void tep_par_sort_int(void *raw, void *unused) {
    (void)unused;
    TepParIntSort *job = raw;
    size_t n = job->view.len;
    if (job->workers > 1 && n >= 2 * TEP_PAR_INT_GRAIN) {
        size_t cut = job->split(job->view.data, n, job->is_signed);
        // Never recurse on a pathological split. The serial algorithm
        // has its own duplicate-key shortcut and heapsort fallback.
        if (cut >= n / 8 && cut <= n - n / 8) {
            TepParIntSort left = *job, right = *job;
            left.view.len = left.view.cap = cut;
            right.view.data += cut * job->stride;
            right.view.len = right.view.cap = n - cut;
            left.workers = job->workers / 2;
            right.workers -= left.workers;
            tep_rt_par_join(job->pool, &left, tep_par_sort_int, NULL,
                            &right, tep_par_sort_int, NULL);
            return;
        }
    }
    job->sort(&job->view, job->is_signed);
}

#define TEP_PAR_INT_SORT(bits, T)                                                   \
static size_t tep_par_split##bits(unsigned char *raw, size_t n, unsigned neg) {      \
    T *a = (T *)raw;                                                                \
    T sign = neg ? (T)(UINT64_C(1) << (bits - 1)) : 0;                              \
    T pivot = sort_pivot##bits(a, n, sign);                                         \
    return sort_split##bits(a, n, sign, pivot);                                     \
}                                                                                   \
void tep_rt_par_sort##bits(unsigned char *data, size_t n, unsigned neg) {            \
    if (n <= 1) return;                                                             \
    TepParPool *pool = n >= 2 * TEP_PAR_INT_GRAIN ? tep_par_resolve_pool(NULL) : NULL; \
    TepParIntSort job = {pool, {data, n, n}, pool ? pool->num_threads : 1,          \
                         sizeof(T), neg, tep_rt_sort##bits, tep_par_split##bits};    \
    tep_par_sort_int(&job, NULL);                                                   \
}

TEP_PAR_INT_SORT(8, uint8_t)
TEP_PAR_INT_SORT(16, uint16_t)
TEP_PAR_INT_SORT(32, uint32_t)
TEP_PAR_INT_SORT(64, uint64_t)
#undef TEP_PAR_INT_SORT
