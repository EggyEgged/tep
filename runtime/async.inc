#ifndef TEP_RUNTIME_ASYNC_INC
#define TEP_RUNTIME_ASYNC_INC

// Optional native epoll + monotonic timer + thread-pool async runtime for tep.
//
// Pinned Future ABI (unchanged from minimal runtime):
//   Future value layout: { void *state, const void *const *vtable }
//   vtable[0]: void (*drop_fn)(void *state)   (drops live state and frees frame)
//   vtable[1]: uint8_t (*poll_fn)(void *state, void *cx, void *out)
//              returns 0 = Pending, 1 = Ready (result written to *out when non-null)
//
// Preserved entry points:
//   #endif

void *tep_rt_async_alloc(size_t size);
//   void tep_rt_async_block_on(void *state, const void *const *vtable, void *out);
//
// Internal C helper contract for async I/O (runtime/async_io.inc):
//   void *tep_rt_async_cx_waker(void *cx);
//     Clones and returns a ref-counted waker handle from poll context `cx`, or
//     NULL if `cx == NULL`. Caller owns the returned ref and must pass it to
//     `tep_rt_async_waker_drop` or transfer ownership to
//     `tep_rt_async_submit_blocking`.
//   void tep_rt_async_waker_wake(void *waker);
//     Thread-safe wakeup for the task/root associated with `waker`. Does NOT
//     consume the caller's ref. Safe no-op if `waker == NULL` or already done.
//   void tep_rt_async_waker_drop(void *waker);
//     Drops one ref to `waker` and frees it when refs reach 0. Safe on NULL.
//   int tep_rt_async_reactor_register_fd(void *cx, int fd, uint32_t events);
//     Registers or updates `fd` on the active runtime's edge-triggered epoll
//     instance. Returns 0 on success, -1 on error (sets errno).
//   int tep_rt_async_reactor_wait_fd(void *cx, int fd, uint32_t events,
//                                    uint64_t *ready_events_out);
//     Auto-registers `fd` if needed, consumes any already-observed matching
//     events (including EPOLLERR/EPOLLHUP/EPOLLRDHUP for read waits) and
//     returns 1 with `*ready_events_out` populated (if non-NULL). Otherwise
//     arms a direction-specific waker (independent read/write slots) and
//     returns 0. Returns -1 on error (sets errno).
//   int tep_rt_async_reactor_deregister_fd(int fd);
//     Removes `fd` from the active runtime's epoll table and drops any armed
//     wakers. Returns 0 on success, -1 if not active or invalid fd.
//   int tep_rt_async_submit_blocking(void (*fn)(void *arg), void *arg,
//                                    void (*cleanup_fn)(void *arg), void *waker);
//     Submits blocking work to the active runtime's lazy-started bounded worker
//     pool (4 threads). Always takes ownership of `waker` (waking then dropping
//     it after `fn` completes, or just dropping it on error/shutdown) and calls
//     `cleanup_fn(arg)` if non-NULL after `fn` finishes or on unstarted shutdown.
//     If called with no active runtime, runs `fn(arg)` inline, wakes+drops
//     `waker`, and calls `cleanup_fn(arg)`. Returns 0 on success, -1 on error.
//
// Lock ordering (strictly non-nested across distinct subsystems):
//   - `rt->life_mu` serializes idempotent shutdown only.
//   - `rt->tasks_mu`, `rt->queue_mu`, `rt->timer_mu`, `rt->io_mu`,
//     `rt->pool_mu`, and primitive mutexes (`mutex->mu`, `ch->mu`, `list->mu`)
//     are never held while invoking `poll_fn`, `drop_fn`, `waker_wake`, or
//     `waker_drop`.

#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __APPLE__
#include "kqueue.inc"
#elif !defined(_WIN32)
#include <sys/epoll.h>
#include <sys/eventfd.h>
typedef struct epoll_event TepReadyEvent;
#define tep_reactor_wait epoll_wait
static void tep_reactor_delete(int q, int fd) {
    (void)epoll_ctl(q, EPOLL_CTL_DEL, fd, NULL);
}
#endif
#include <time.h>
#include <unistd.h>

#ifndef TEP_DROP_FN_DEFINED
#define TEP_DROP_FN_DEFINED
typedef void (*TepDropFn)(void *);
#endif

typedef void (*TepAsyncDropFn)(void *state);
typedef uint8_t (*TepAsyncPollFn)(void *state, void *cx, void *out);

_Static_assert(sizeof(TepAsyncDropFn) == sizeof(const void *), "function pointer size mismatch");
_Static_assert(sizeof(TepAsyncPollFn) == sizeof(const void *), "function pointer size mismatch");

typedef struct TepAsyncFuture {
    void *state;
    const void *const *vtable;
} TepAsyncFuture;

static _Noreturn void tep_async_panic(const char *msg) {
    tep_rt_panic("async", msg, strlen(msg));
}

static size_t tep_async_norm_align(size_t align) {
    if (align == 0) align = 1;
    if ((align & (align - 1)) != 0) tep_async_panic("alignment must be a power of two");
    if (align < sizeof(void *)) align = sizeof(void *);
    return align;
}

static size_t tep_async_align_up(size_t val, size_t align) {
    size_t mask = align - 1;
    if (val > SIZE_MAX - mask) tep_async_panic("allocation size overflow");
    return (val + mask) & ~mask;
}

static void *tep_async_alloc_aligned(size_t size, size_t align) {
    size_t eff_align = tep_async_norm_align(align);
    size_t alloc_size = size ? size : 1;
    void *ptr = NULL;
    if (posix_memalign(&ptr, eff_align, alloc_size) != 0 || !ptr) {
        tep_async_panic("allocation failed");
    }
    memset(ptr, 0, alloc_size);
    return ptr;
}

static void tep_async_future_unpack(const void *const *vtable,
                                    TepAsyncDropFn *drop_out,
                                    TepAsyncPollFn *poll_out) {
    TepAsyncDropFn drop_fn = NULL;
    TepAsyncPollFn poll_fn = NULL;
    if (vtable) {
        memcpy(&drop_fn, &vtable[0], sizeof(drop_fn));
        memcpy(&poll_fn, &vtable[1], sizeof(poll_fn));
    }
    if (drop_out) *drop_out = drop_fn;
    if (poll_out) *poll_out = poll_fn;
}

static void tep_async_future_drop(TepAsyncFuture *fut) {
    if (!fut || !fut->state) return;
    TepAsyncDropFn drop_fn = NULL;
    tep_async_future_unpack(fut->vtable, &drop_fn, NULL);
    void *state = fut->state;
    fut->state = NULL;
    fut->vtable = NULL;
    if (drop_fn) drop_fn(state);
}

static uint8_t tep_async_future_poll(TepAsyncFuture *fut, void *cx, void *out) {
    if (!fut || !fut->state || !fut->vtable) tep_async_panic("invalid future");
    TepAsyncPollFn poll_fn = NULL;
    tep_async_future_unpack(fut->vtable, NULL, &poll_fn);
    if (!poll_fn) tep_async_panic("invalid future poll function");
    return poll_fn(fut->state, cx, out);
}

static uint64_t tep_async_now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) tep_async_panic("clock_gettime failed");
    if (ts.tv_sec < 0) return 0;
    return (uint64_t)ts.tv_sec * 1000000000ULL + (uint64_t)ts.tv_nsec;
}

static uint64_t tep_async_add_sat(uint64_t a, uint64_t b) {
    return (b > UINT64_MAX - a) ? UINT64_MAX : a + b;
}

#ifdef __APPLE__
#define tep_reactor_signal tep_kqueue_signal
#elif defined(_WIN32)
// Completion packets from the blocking I/O pool, worker queues and timers
// share the same reactor wake channel. No CRT descriptor crosses this API.
static void tep_reactor_signal(HANDLE port) {
    if (!PostQueuedCompletionStatus(port, 0, 0, NULL))
        tep_async_panic("completion port wake failed");
}
#else
static void tep_reactor_signal(int fd) {
    if (fd < 0) return;
    uint64_t one = 1;
    for (;;) {
        ssize_t n = write(fd, &one, sizeof(one));
        if (n == (ssize_t)sizeof(one)) return;
        if (n < 0 && errno == EINTR) continue;
        // EAGAIN means counter is already saturated and readable.
        return;
    }
}

static void tep_async_eventfd_drain(int fd) {
    if (fd < 0) return;
    uint64_t val = 0;
    for (;;) {
        ssize_t n = read(fd, &val, sizeof(val));
        if (n < 0 && errno == EINTR) continue;
        return;
    }
}

#endif

void *tep_rt_async_alloc(size_t size) {
    void *ptr = calloc(1, size ? size : 1);
    if (!ptr) tep_async_panic("allocation failed");
    return ptr;
}

// ---------------------------------------------------------------------------
// Forward declarations for core runtime, tasks, wakers, timers, reactor, pool
// ---------------------------------------------------------------------------

typedef struct TepAsyncRuntime TepAsyncRuntime;
typedef struct TepAsyncTask TepAsyncTask;
typedef struct TepAsyncWaker TepAsyncWaker;
typedef struct TepAsyncRootWaiter TepAsyncRootWaiter;
typedef struct TepAsyncTimer TepAsyncTimer;
typedef struct TepAsyncFdEntry TepAsyncFdEntry;
typedef struct TepAsyncBlockingJob TepAsyncBlockingJob;

enum {
    TEP_ASYNC_TASK_POLLING = 1u,
    TEP_ASYNC_TASK_NOTIFIED = 2u,
    TEP_ASYNC_TASK_QUEUED = 4u,
    TEP_ASYNC_TASK_DONE = 8u,
    TEP_ASYNC_TASK_CANCELLED = 16u,
    TEP_ASYNC_TASK_CLEANED = 64u,
};

enum {
    TEP_ASYNC_WAKER_TASK = 0,
    TEP_ASYNC_WAKER_ROOT = 1,
};

enum {
    TEP_ASYNC_BLOCKING_WORKERS = 4,
    TEP_ASYNC_MAX_WORKERS = 64,
    TEP_ASYNC_EPOLL_BATCH = 64,
    TEP_ASYNC_ROOT_BUDGET = 64,
    TEP_ASYNC_FD_BUCKETS = 32,
};

// First member of both pinned owners. Poll borrows this reference. Each
// escaping waker holds one ordinary owner reference until its final drop.
struct TepAsyncWaker {
    _Atomic size_t refs;
    int kind;
};

typedef struct TepAsyncCx {
    TepAsyncWaker *waker;
    TepAsyncRuntime *rt;
    unsigned char yielded; // poll-local only, never exposed to remote wakers
} TepAsyncCx;

struct TepAsyncRootWaiter {
    TepAsyncWaker waker;
    TepAsyncRuntime *rt;
    int multi_thread;
    _Atomic int notified;
    _Atomic int done;
    pthread_mutex_t mu;
    pthread_cond_t cv;
};

struct TepAsyncTask {
    TepAsyncWaker waker;
    _Atomic unsigned state;
    TepAsyncRuntime *rt;

    // Doubly-linked list node for rt->active_tasks (guarded by rt->tasks_mu).
    TepAsyncTask *active_prev;
    TepAsyncTask *active_next;

    // Ready queue link (guarded by rt->queue_mu).
    TepAsyncTask *q_next;

    // Only the poll owner writes fut and the result. DONE publishes the
    // result to the consuming join handle. The two may race over one waker.
    TepAsyncFuture fut;
    _Atomic(TepAsyncWaker *) join_waker;
    unsigned char in_active; // guarded by rt->tasks_mu
    unsigned char inline_output;
    unsigned char has_output;
    unsigned char output_consumed;
    size_t out_size;
    TepDropFn out_drop_fn;
    unsigned char *out_buf;
};

struct TepAsyncTimer {
    _Atomic size_t refs;
    uint64_t deadline_ns;
    uint64_t seq;
    size_t heap_idx; // SIZE_MAX when not in heap
    int fired;
    int cancelled;
    TepAsyncWaker *waker;
};

struct TepAsyncFdEntry {
    int fd;
    uint32_t armed_events;
    uint32_t ready_events;
    int in_epoll;
    uint64_t token;
    TepAsyncWaker *read_waker;
    TepAsyncWaker *write_waker;
    TepAsyncFdEntry *next;
    TepAsyncFdEntry *token_next;
};

struct TepAsyncBlockingJob {
    void (*fn)(void *arg);
    void *arg;
    void (*cleanup_fn)(void *arg);
    TepAsyncWaker *waker;
    TepAsyncBlockingJob *next;
};

struct TepAsyncRuntime {
    _Atomic size_t user_refs;
    _Atomic size_t core_refs;
    int multi_thread;

    pthread_mutex_t life_mu;
    int shutdown_done;
    _Atomic int shutting_down;

    // epoll + eventfd reactor.
#ifdef _WIN32
    HANDLE wake_fd;
#else
    int epoll_fd;
    int wake_fd;
#endif
    _Atomic int wake_pending;
    _Atomic int has_reactor_sources; // sticky once a timer or descriptor is registered

    // Active task registry (guarded by tasks_mu).
    pthread_mutex_t tasks_mu;
    TepAsyncTask *active_head;
    TepAsyncTask *active_tail;

    // Ready queue (guarded by queue_mu).
    pthread_mutex_t queue_mu;
    pthread_cond_t queue_cv;
    TepAsyncTask *q_head;
    TepAsyncTask *q_tail;
    _Atomic size_t q_len; // writers serialized by queue_mu, snapshot for the poll budget

    // Timer binary min-heap (guarded by timer_mu).
    pthread_mutex_t timer_mu;
    TepAsyncTimer **timers;
    size_t timer_len;
    size_t timer_cap;
    uint64_t timer_seq;

    // Epoll fd hash table (guarded by io_mu).
    pthread_mutex_t io_mu;
    TepAsyncFdEntry **fd_buckets;
    size_t fd_bucket_count;
    size_t fd_count;
    uint64_t fd_token_seq;

    // Multi-thread worker & reactor threads.
    pthread_t *workers;
    size_t worker_count;
    int workers_started;
    pthread_t reactor_thread;
    int reactor_started;

    // Lazy blocking-I/O helper worker pool (guarded by pool_mu).
    pthread_mutex_t pool_mu;
    pthread_cond_t pool_cv;
    TepAsyncBlockingJob *pool_head;
    TepAsyncBlockingJob *pool_tail;
    pthread_t pool_threads[TEP_ASYNC_BLOCKING_WORKERS];
    int pool_started;
    int pool_stop;
};

// Thread-local current active runtime pointer.
static _Thread_local TepAsyncRuntime *tep_async_tls_rt;

static TepAsyncRuntime *tep_async_current_rt(void) {
    return tep_async_tls_rt;
}

static void tep_async_set_current_rt(TepAsyncRuntime *rt) {
    tep_async_tls_rt = rt;
}

// ---------------------------------------------------------------------------
// Ref-counting helpers
// ---------------------------------------------------------------------------

static TepAsyncRuntime *tep_async_rt_retain_core(TepAsyncRuntime *rt) {
    if (rt) (void)atomic_fetch_add_explicit(&rt->core_refs, 1, memory_order_relaxed);
    return rt;
}

static void tep_async_rt_release_core(TepAsyncRuntime *rt) {
    if (!rt) return;
    if (atomic_fetch_sub_explicit(&rt->core_refs, 1, memory_order_acq_rel) != 1) return;
#ifdef _WIN32
    CloseHandle(rt->wake_fd);
#else
    if (rt->epoll_fd >= 0) close(rt->epoll_fd);
#ifndef __APPLE__
    if (rt->wake_fd >= 0) close(rt->wake_fd);
#endif
#endif
    free(rt->timers);
    free(rt->fd_buckets);
    free(rt->workers);
    pthread_cond_destroy(&rt->pool_cv);
    pthread_mutex_destroy(&rt->pool_mu);
    pthread_mutex_destroy(&rt->io_mu);
    pthread_mutex_destroy(&rt->timer_mu);
    pthread_cond_destroy(&rt->queue_cv);
    pthread_mutex_destroy(&rt->queue_mu);
    pthread_mutex_destroy(&rt->tasks_mu);
    pthread_mutex_destroy(&rt->life_mu);
    free(rt);
}

static void tep_async_root_release(TepAsyncRootWaiter *root) {
    if (!root) return;
    if (atomic_fetch_sub_explicit(&root->waker.refs, 1, memory_order_acq_rel) != 1) return;
    if (root->multi_thread) {
        pthread_cond_destroy(&root->cv);
        pthread_mutex_destroy(&root->mu);
    }
    tep_async_rt_release_core(root->rt);
    free(root);
}

void tep_rt_async_waker_drop(void *waker);
void tep_rt_async_waker_wake(void *waker);

static TepAsyncTask *tep_async_task_retain(TepAsyncTask *task) {
    if (task) (void)atomic_fetch_add_explicit(&task->waker.refs, 1, memory_order_relaxed);
    return task;
}

static void tep_async_task_release_refs(TepAsyncTask *task, size_t refs) {
    if (!task) return;
    if (atomic_fetch_sub_explicit(&task->waker.refs, refs, memory_order_acq_rel) != refs) return;
    // Defensive cleanup if a future somehow survived until final task release.
    if (task->fut.state) tep_async_future_drop(&task->fut);
    tep_rt_async_waker_drop(atomic_load_explicit(&task->join_waker, memory_order_relaxed));
    if (task->has_output && !task->output_consumed && task->out_drop_fn && task->out_buf) {
        task->out_drop_fn(task->out_buf);
    }
    if (!task->inline_output) free(task->out_buf);
    tep_async_rt_release_core(task->rt);
    free(task);
}

static void tep_async_task_release(TepAsyncTask *task) {
    tep_async_task_release_refs(task, 1);
}

static TepAsyncWaker *tep_async_waker_retain(TepAsyncWaker *w) {
    if (w) (void)atomic_fetch_add_explicit(&w->refs, 1, memory_order_relaxed);
    return w;
}

void *tep_rt_async_cx_waker(void *cx) {
    if (!cx) return NULL;
    TepAsyncCx *ctx = (TepAsyncCx *)cx;
    if (!ctx->waker) return NULL;
    return tep_async_waker_retain(ctx->waker);
}

void tep_rt_async_waker_drop(void *waker) {
    if (!waker) return;
    TepAsyncWaker *w = (TepAsyncWaker *)waker;
    if (w->kind == TEP_ASYNC_WAKER_TASK) {
        tep_async_task_release((TepAsyncTask *)w);
    } else {
        tep_async_root_release((TepAsyncRootWaiter *)w);
    }
}

// ---------------------------------------------------------------------------
// Ready queue & wakeup helpers
// ---------------------------------------------------------------------------

static void tep_async_signal_rt(TepAsyncRuntime *rt) {
    if (!rt) return;
    if (!atomic_exchange_explicit(&rt->wake_pending, 1, memory_order_seq_cst)) {
        tep_reactor_signal(rt->wake_fd);
    }
}

// Takes one strong reference, including on shutdown. Initial publication
// prepays it. Requeue transfers the worker's reference, since after publication
// the worker cannot inspect a task that might already be executing elsewhere.
static void tep_async_enqueue_task(TepAsyncRuntime *rt, TepAsyncTask *task) {
    if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        (void)atomic_fetch_and_explicit(&task->state, ~TEP_ASYNC_TASK_QUEUED, memory_order_acq_rel);
        tep_async_task_release(task);
        return;
    }
    pthread_mutex_lock(&rt->queue_mu);
    if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        pthread_mutex_unlock(&rt->queue_mu);
        (void)atomic_fetch_and_explicit(&task->state, ~TEP_ASYNC_TASK_QUEUED, memory_order_acq_rel);
        tep_async_task_release(task);
        return;
    }
    task->q_next = NULL;
    if (rt->q_tail) {
        rt->q_tail->q_next = task;
    } else {
        rt->q_head = task;
    }
    rt->q_tail = task;
    size_t len = atomic_load_explicit(&rt->q_len, memory_order_relaxed);
    atomic_store_explicit(&rt->q_len, len + 1, memory_order_release);
    if (rt->multi_thread) {
        pthread_cond_signal(&rt->queue_cv);
        pthread_mutex_unlock(&rt->queue_mu);
    } else {
        pthread_mutex_unlock(&rt->queue_mu);
        // The single driver is executing this submission and will check
        // its queue before parking. A remote producer still signals.
        if (tep_async_current_rt() != rt) tep_async_signal_rt(rt);
    }
}

static TepAsyncTask *tep_async_pop_task_locked(TepAsyncRuntime *rt) {
    TepAsyncTask *t = rt->q_head;
    if (!t) return NULL;
    rt->q_head = t->q_next;
    if (!rt->q_head) rt->q_tail = NULL;
    t->q_next = NULL;
    size_t len = atomic_load_explicit(&rt->q_len, memory_order_relaxed);
    atomic_store_explicit(&rt->q_len, len - 1, memory_order_release);
    return t;
}

static void tep_async_task_schedule_wake(TepAsyncTask *task) {
    unsigned st = atomic_load_explicit(&task->state, memory_order_acquire);
    for (;;) {
        if (st & (TEP_ASYNC_TASK_DONE | TEP_ASYNC_TASK_CANCELLED)) return;
        if (st & TEP_ASYNC_TASK_POLLING) {
            if (atomic_compare_exchange_weak_explicit(&task->state, &st,
                                                      st | TEP_ASYNC_TASK_NOTIFIED,
                                                      memory_order_acq_rel,
                                                      memory_order_acquire)) {
                return;
            }
            continue;
        }
        if (st & TEP_ASYNC_TASK_QUEUED) return;
        if (atomic_compare_exchange_weak_explicit(&task->state, &st,
                                                  st | TEP_ASYNC_TASK_QUEUED,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            tep_async_enqueue_task(task->rt, tep_async_task_retain(task));
            return;
        }
    }
}

void tep_rt_async_waker_wake(void *waker) {
    if (!waker) return;
    TepAsyncWaker *w = (TepAsyncWaker *)waker;
    if (w->kind == TEP_ASYNC_WAKER_TASK) {
        tep_async_task_schedule_wake((TepAsyncTask *)w);
        return;
    }
    TepAsyncRootWaiter *root = (TepAsyncRootWaiter *)w;
    if (atomic_load_explicit(&root->done, memory_order_acquire)) return;
    if (root->multi_thread) {
        pthread_mutex_lock(&root->mu);
        if (!atomic_load_explicit(&root->done, memory_order_acquire)) {
            atomic_store_explicit(&root->notified, 1, memory_order_release);
            pthread_cond_signal(&root->cv);
        }
        pthread_mutex_unlock(&root->mu);
    } else {
        atomic_store_explicit(&root->notified, 1, memory_order_seq_cst);
        if (tep_async_current_rt() != root->rt) tep_async_signal_rt(root->rt);
    }
}

// ---------------------------------------------------------------------------
// Active task list & execution
// ---------------------------------------------------------------------------

// A Runtime is neither Send nor Sync. On a current-thread executor only
// the owner can register, poll or remove tasks. External wakes and cancels
// still take queue_mu, and never touch the active list.
static void tep_async_active_add(TepAsyncRuntime *rt, TepAsyncTask *task) {
    if (rt->multi_thread) pthread_mutex_lock(&rt->tasks_mu);
    task->active_prev = rt->active_tail;
    task->active_next = NULL;
    if (rt->active_tail) {
        rt->active_tail->active_next = task;
    } else {
        rt->active_head = task;
    }
    rt->active_tail = task;
    task->in_active = 1;
    if (rt->multi_thread) pthread_mutex_unlock(&rt->tasks_mu);
}

static size_t tep_async_active_remove(TepAsyncRuntime *rt, TepAsyncTask *task) {
    size_t removed = 0;
    if (rt->multi_thread) pthread_mutex_lock(&rt->tasks_mu);
    if (task->in_active) {
        if (task->active_prev) {
            task->active_prev->active_next = task->active_next;
        } else {
            rt->active_head = task->active_next;
        }
        if (task->active_next) {
            task->active_next->active_prev = task->active_prev;
        } else {
            rt->active_tail = task->active_prev;
        }
        task->active_prev = NULL;
        task->active_next = NULL;
        task->in_active = 0;
        removed = 1;
    }
    if (rt->multi_thread) pthread_mutex_unlock(&rt->tasks_mu);
    return removed;
}

static void tep_async_task_finish(TepAsyncTask *task, unsigned final_bit, int has_output) {
    // Only the poll owner (or shutdown after the workers have joined)
    // can finish a task. No runtime lock spans a destructor or wake.
    if (task->fut.state) tep_async_future_drop(&task->fut);
    if (has_output) task->has_output = 1;
    unsigned st = atomic_load_explicit(&task->state, memory_order_relaxed);
    for (;;) {
        unsigned next = (st & ~(TEP_ASYNC_TASK_POLLING | TEP_ASYNC_TASK_NOTIFIED)) | final_bit | TEP_ASYNC_TASK_CLEANED;
        if (atomic_compare_exchange_weak_explicit(&task->state, &st, next,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            break;
        }
    }
    // Even a null-to-null exchange releases DONE to a later registration.
    TepAsyncWaker *join_waker =
        atomic_exchange_explicit(&task->join_waker, NULL, memory_order_acq_rel);
    if (join_waker) {
        tep_rt_async_waker_wake(join_waker);
        tep_rt_async_waker_drop(join_waker);
    }
    // Finish consumes the worker's strong reference together with the
    // active list entry. Shutdown already detached the latter and passes
    // that one reference as the caller instead.
    size_t active = tep_async_active_remove(task->rt, task);
    tep_async_task_release_refs(task, 1 + active);
}

static void tep_async_run_task(TepAsyncRuntime *rt, TepAsyncTask *task) {
    unsigned st = atomic_load_explicit(&task->state, memory_order_acquire);
    for (;;) {
        if (st & TEP_ASYNC_TASK_DONE) {
            (void)atomic_fetch_and_explicit(&task->state, ~TEP_ASYNC_TASK_QUEUED,
                                            memory_order_acq_rel);
            goto release;
        }
        unsigned next = (st & ~TEP_ASYNC_TASK_QUEUED) | TEP_ASYNC_TASK_POLLING;
        if (atomic_compare_exchange_weak_explicit(&task->state, &st, next,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            st = next;
            break;
        }
    }

    if (st & TEP_ASYNC_TASK_CANCELLED) {
        tep_async_task_finish(task, TEP_ASYNC_TASK_CANCELLED, 0);
        return;
    }

    TepAsyncCx cx = {&task->waker, rt, 0};
    void *out = (task->out_size > 0) ? task->out_buf : NULL;
    uint8_t ready = tep_async_future_poll(&task->fut, &cx, out);

    if (ready) {
        tep_async_task_finish(task, TEP_ASYNC_TASK_DONE, 1);
        return;
    }

    st = atomic_load_explicit(&task->state, memory_order_acquire);
    for (;;) {
        if (st & TEP_ASYNC_TASK_CANCELLED) {
            tep_async_task_finish(task, TEP_ASYNC_TASK_CANCELLED, 0);
            return;
        }
        if (cx.yielded || (st & TEP_ASYNC_TASK_NOTIFIED)) {
            unsigned next = (st & ~(TEP_ASYNC_TASK_POLLING | TEP_ASYNC_TASK_NOTIFIED)) |
                            TEP_ASYNC_TASK_QUEUED;
            if (atomic_compare_exchange_weak_explicit(&task->state, &st, next,
                                                      memory_order_acq_rel,
                                                      memory_order_acquire)) {
                tep_async_enqueue_task(rt, task);
                return;
            }
            continue;
        }
        unsigned next = st & ~TEP_ASYNC_TASK_POLLING;
        if (atomic_compare_exchange_weak_explicit(&task->state, &st, next,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            goto release;
        }
    }
release:
    tep_async_task_release(task);
}

// ---------------------------------------------------------------------------
// Monotonic binary min-heap timer wheel
// ---------------------------------------------------------------------------

static void tep_async_timer_release(TepAsyncTimer *t) {
    if (!t) return;
    if (atomic_fetch_sub_explicit(&t->refs, 1, memory_order_acq_rel) != 1) return;
    if (t->waker) tep_rt_async_waker_drop(t->waker);
    free(t);
}

static int tep_async_timer_less(const TepAsyncTimer *a, const TepAsyncTimer *b) {
    if (a->deadline_ns != b->deadline_ns) return a->deadline_ns < b->deadline_ns;
    return a->seq < b->seq;
}

static void tep_async_timer_swap(TepAsyncRuntime *rt, size_t i, size_t j) {
    TepAsyncTimer *tmp = rt->timers[i];
    rt->timers[i] = rt->timers[j];
    rt->timers[j] = tmp;
    rt->timers[i]->heap_idx = i;
    rt->timers[j]->heap_idx = j;
}

static void tep_async_timer_sift_up(TepAsyncRuntime *rt, size_t i) {
    while (i > 0) {
        size_t parent = (i - 1) / 2;
        if (!tep_async_timer_less(rt->timers[i], rt->timers[parent])) break;
        tep_async_timer_swap(rt, i, parent);
        i = parent;
    }
}

static void tep_async_timer_sift_down(TepAsyncRuntime *rt, size_t i) {
    for (;;) {
        size_t left = 2 * i + 1;
        size_t right = left + 1;
        size_t smallest = i;
        if (left < rt->timer_len && tep_async_timer_less(rt->timers[left], rt->timers[smallest])) {
            smallest = left;
        }
        if (right < rt->timer_len && tep_async_timer_less(rt->timers[right], rt->timers[smallest])) {
            smallest = right;
        }
        if (smallest == i) break;
        tep_async_timer_swap(rt, i, smallest);
        i = smallest;
    }
}

static TepAsyncTimer *tep_async_timer_schedule(TepAsyncRuntime *rt, uint64_t deadline_ns,
                                               TepAsyncWaker *waker) {
    TepAsyncTimer *t = (TepAsyncTimer *)calloc(1, sizeof(*t));
    if (!t) tep_async_panic("timer allocation failed");
    atomic_init(&t->refs, 2); // 1 for caller, 1 for heap
    t->deadline_ns = deadline_ns;
    t->heap_idx = SIZE_MAX;
    t->waker = waker; // takes ownership

    int wake_reactor = 0;
    pthread_mutex_lock(&rt->timer_mu);
    if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        t->cancelled = 1;
        TepAsyncWaker *old = t->waker;
        t->waker = NULL;
        pthread_mutex_unlock(&rt->timer_mu);
        tep_rt_async_waker_drop(old);
        tep_async_timer_release(t); // drop heap ref
        return t;
    }
    if (rt->timer_len == rt->timer_cap) {
        size_t new_cap = rt->timer_cap ? rt->timer_cap * 2 : 16;
        TepAsyncTimer **next =
            (TepAsyncTimer **)realloc(rt->timers, new_cap * sizeof(*rt->timers));
        if (!next) {
            pthread_mutex_unlock(&rt->timer_mu);
            tep_async_panic("timer heap allocation failed");
        }
        rt->timers = next;
        rt->timer_cap = new_cap;
        atomic_store_explicit(&rt->has_reactor_sources, 1, memory_order_release);
    }
    t->seq = ++rt->timer_seq;
    size_t idx = rt->timer_len++;
    rt->timers[idx] = t;
    t->heap_idx = idx;
    tep_async_timer_sift_up(rt, idx);
    if (t->heap_idx == 0) wake_reactor = 1;
    pthread_mutex_unlock(&rt->timer_mu);

    if (wake_reactor && rt->multi_thread) {
        tep_async_signal_rt(rt);
    }
    return t;
}

static void tep_async_timer_cancel(TepAsyncRuntime *rt, TepAsyncTimer *t) {
    if (!t) return;
    TepAsyncWaker *old_waker = NULL;
    int removed = 0;
    if (rt) {
        pthread_mutex_lock(&rt->timer_mu);
        t->cancelled = 1;
        old_waker = t->waker;
        t->waker = NULL;
        if (t->heap_idx != SIZE_MAX) {
            size_t idx = t->heap_idx;
            size_t last = --rt->timer_len;
            t->heap_idx = SIZE_MAX;
            if (idx != last) {
                rt->timers[idx] = rt->timers[last];
                rt->timers[idx]->heap_idx = idx;
                tep_async_timer_sift_up(rt, idx);
                tep_async_timer_sift_down(rt, rt->timers[idx]->heap_idx);
            }
            removed = 1;
        }
        pthread_mutex_unlock(&rt->timer_mu);
    } else {
        old_waker = t->waker;
        t->waker = NULL;
    }
    if (old_waker) tep_rt_async_waker_drop(old_waker);
    if (removed) tep_async_timer_release(t); // drop heap ref
    tep_async_timer_release(t);              // drop caller ref
}

static int tep_async_timer_is_fired(TepAsyncRuntime *rt, TepAsyncTimer *t) {
    if (!t) return 1;
    if (!rt) return 1;
    pthread_mutex_lock(&rt->timer_mu);
    int fired = t->fired;
    pthread_mutex_unlock(&rt->timer_mu);
    return fired;
}

static void tep_async_timer_update_waker(TepAsyncRuntime *rt, TepAsyncTimer *t,
                                           TepAsyncWaker *new_waker) {
    if (!t || !rt || !new_waker) {
        tep_rt_async_waker_drop(new_waker);
        return;
    }
    pthread_mutex_lock(&rt->timer_mu);
    TepAsyncWaker *old = NULL;
    if (!t->fired && !t->cancelled) {
        old = t->waker;
        t->waker = new_waker;
    } else {
        old = new_waker;
    }
    pthread_mutex_unlock(&rt->timer_mu);
    tep_rt_async_waker_drop(old);
}

static int tep_async_fire_timers(TepAsyncRuntime *rt) {
    uint64_t now = tep_async_now_ns();
    TepAsyncWaker *local_stack[32];
    TepAsyncWaker **wakers = local_stack;
    size_t cap = 32;
    size_t count = 0;
    int fired_any = 0;

    pthread_mutex_lock(&rt->timer_mu);
    while (rt->timer_len > 0 && rt->timers[0]->deadline_ns <= now) {
        TepAsyncTimer *t = rt->timers[0];
        size_t last = --rt->timer_len;
        t->heap_idx = SIZE_MAX;
        if (last > 0) {
            rt->timers[0] = rt->timers[last];
            rt->timers[0]->heap_idx = 0;
            tep_async_timer_sift_down(rt, 0);
        }
        t->fired = 1;
        fired_any = 1;
        TepAsyncWaker *wk = t->waker;
        t->waker = NULL;
        // Release heap ref after unlocking to avoid recursive free under lock?
        // Actually drop waker & timer release cleanly outside the lock.
        if (wk) {
            if (count == cap) {
                size_t new_cap = cap * 2;
                TepAsyncWaker **next = (wakers == local_stack)
                                           ? (TepAsyncWaker **)malloc(new_cap * sizeof(*next))
                                           : (TepAsyncWaker **)realloc(wakers,
                                                                       new_cap * sizeof(*next));
                if (!next) {
                    // Fallback: drop waker later; avoid OOM crash while holding lock.
                    pthread_mutex_unlock(&rt->timer_mu);
                    tep_rt_async_waker_wake(wk);
                    tep_rt_async_waker_drop(wk);
                    tep_async_timer_release(t);
                    pthread_mutex_lock(&rt->timer_mu);
                    continue;
                }
                if (wakers == local_stack) {
                    memcpy(next, local_stack, count * sizeof(*next));
                }
                wakers = next;
                cap = new_cap;
            }
            wakers[count++] = wk;
        }
        // Note: timer might still be referenced by caller; if caller already
        // released, only heap ref remains, so we cannot release while holding
        // lock if caller had a waker inside; actually caller only drops waker
        // separately, so releasing timer ref here is fine because waker is NULL.
        if (atomic_fetch_sub_explicit(&t->refs, 1, memory_order_acq_rel) == 1) {
            free(t);
        }
    }
    pthread_mutex_unlock(&rt->timer_mu);

    for (size_t i = 0; i < count; i++) {
        tep_rt_async_waker_wake(wakers[i]);
        tep_rt_async_waker_drop(wakers[i]);
    }
    if (wakers != local_stack) free(wakers);
    return fired_any;
}

static int tep_async_next_timeout_ms(TepAsyncRuntime *rt) {
    pthread_mutex_lock(&rt->timer_mu);
    if (rt->timer_len == 0) {
        pthread_mutex_unlock(&rt->timer_mu);
        return -1;
    }
    uint64_t deadline = rt->timers[0]->deadline_ns;
    pthread_mutex_unlock(&rt->timer_mu);

    uint64_t now = tep_async_now_ns();
    if (deadline <= now) return 0;
    uint64_t delta_ns = deadline - now;
    uint64_t ms = (delta_ns + 999999ULL) / 1000000ULL;
    if (ms > (uint64_t)INT_MAX) ms = (uint64_t)INT_MAX;
    return (int)ms;
}

// ---------------------------------------------------------------------------
// epoll reactor fd table & internal helpers for runtime/async_io.inc
// ---------------------------------------------------------------------------

#ifdef _WIN32
static void tep_async_poll_reactor(TepAsyncRuntime *rt, int timeout_ms) {
    DWORD bytes;
    ULONG_PTR key;
    OVERLAPPED *result;
    DWORD timeout = timeout_ms < 0 ? INFINITE : (DWORD)timeout_ms;
    if (!GetQueuedCompletionStatus(rt->wake_fd, &bytes, &key, &result, timeout)
        && GetLastError() != WAIT_TIMEOUT)
        tep_async_panic("completion port wait failed");
}
#else
static size_t tep_async_fd_hash(TepAsyncRuntime *rt, int fd) {
    return ((size_t)(unsigned)fd * 2654435761u) & (rt->fd_bucket_count - 1);
}

static TepAsyncFdEntry *tep_async_fd_find_locked(TepAsyncRuntime *rt, int fd) {
    size_t idx = tep_async_fd_hash(rt, fd);
    for (TepAsyncFdEntry *e = rt->fd_buckets[idx]; e; e = e->next) {
        if (e->fd == fd) return e;
    }
    return NULL;
}

// The second half indexes kernel events by generation, without truncating
// tokens or handing a kernel event a pointer to a freed registration.
static size_t tep_async_token_hash(TepAsyncRuntime *rt, uint64_t token) {
    return rt->fd_bucket_count + ((size_t)token & (rt->fd_bucket_count - 1));
}

static TepAsyncFdEntry *tep_async_fd_find_by_token_locked(TepAsyncRuntime *rt, uint64_t token) {
    if (!rt->fd_buckets) return NULL;
    size_t i = tep_async_token_hash(rt, token);
    for (TepAsyncFdEntry *e = rt->fd_buckets[i]; e; e = e->token_next) {
        if (e->token == token) return e;
    }
    return NULL;
}

static void tep_async_fd_index_locked(TepAsyncRuntime *rt, TepAsyncFdEntry *e) {
    size_t i = tep_async_fd_hash(rt, e->fd);
    size_t j = tep_async_token_hash(rt, e->token);
    e->next = rt->fd_buckets[i];
    e->token_next = rt->fd_buckets[j];
    rt->fd_buckets[i] = e;
    rt->fd_buckets[j] = e;
}

static void tep_async_fd_grow_locked(TepAsyncRuntime *rt) {
    size_t old_count = rt->fd_bucket_count;
    if (old_count > SIZE_MAX / (4 * sizeof(TepAsyncFdEntry *))) return;
    TepAsyncFdEntry **fresh = (TepAsyncFdEntry **)calloc(old_count * 4, sizeof(*fresh));
    if (!fresh) return; // Growth is optional. The old chains remain usable.
    TepAsyncFdEntry **old = rt->fd_buckets;
    rt->fd_buckets = fresh;
    rt->fd_bucket_count *= 2;
    for (size_t i = 0; i < old_count; i++) {
        TepAsyncFdEntry *e = old[i];
        while (e) {
            TepAsyncFdEntry *next = e->next;
            tep_async_fd_index_locked(rt, e);
            e = next;
        }
    }
    free(old);
}

static TepAsyncFdEntry *tep_async_fd_get_or_create_locked(TepAsyncRuntime *rt, int fd) {
    if (!rt->fd_buckets) {
        rt->fd_buckets = (TepAsyncFdEntry **)calloc(2 * rt->fd_bucket_count, sizeof(*rt->fd_buckets));
        if (!rt->fd_buckets) tep_async_panic("fd table allocation failed");
        atomic_store_explicit(&rt->has_reactor_sources, 1, memory_order_release);
    }
    TepAsyncFdEntry *e = tep_async_fd_find_locked(rt, fd);
    if (e) return e;
    e = (TepAsyncFdEntry *)calloc(1, sizeof(*e));
    if (!e) return NULL;
    e->fd = fd;
    e->token = ++rt->fd_token_seq;
    if (rt->fd_count / 4 >= rt->fd_bucket_count) tep_async_fd_grow_locked(rt);
    tep_async_fd_index_locked(rt, e);
    rt->fd_count++;
    return e;
}

static void tep_async_fd_unindex_token_locked(TepAsyncRuntime *rt, TepAsyncFdEntry *e) {
    TepAsyncFdEntry **link = &rt->fd_buckets[tep_async_token_hash(rt, e->token)];
    while (*link != e) link = &(*link)->token_next;
    *link = e->token_next;
}

static int tep_async_fd_update_epoll_locked(TepAsyncRuntime *rt, TepAsyncFdEntry *e,
                                            uint32_t events) {
    uint32_t want = events | EPOLLET | EPOLLERR | EPOLLHUP;
    if (want & (EPOLLIN | EPOLLPRI)) want |= EPOLLRDHUP;
    uint32_t combined = e->armed_events | want;
#ifdef __APPLE__
    if (combined != e->armed_events &&
        tep_kqueue_update(rt->epoll_fd, e->fd, combined, e->token) < 0) return -1;
    e->in_epoll = 1;
    e->armed_events = combined;
#else
    struct epoll_event ev;
    memset(&ev, 0, sizeof(ev));
    ev.events = combined;
    ev.data.u64 = e->token;
    if (!e->in_epoll) {
        if (epoll_ctl(rt->epoll_fd, EPOLL_CTL_ADD, e->fd, &ev) != 0) {
            if (errno != EEXIST) return -1;
            if (epoll_ctl(rt->epoll_fd, EPOLL_CTL_MOD, e->fd, &ev) != 0) return -1;
        }
        e->in_epoll = 1;
        e->armed_events = combined;
        return 0;
    }
    if (combined != e->armed_events) {
        if (epoll_ctl(rt->epoll_fd, EPOLL_CTL_MOD, e->fd, &ev) != 0) {
            if (errno != ENOENT) return -1;
            if (epoll_ctl(rt->epoll_fd, EPOLL_CTL_ADD, e->fd, &ev) != 0) return -1;
        }
        e->armed_events = combined;
    }
#endif
    return 0;
}

int tep_rt_async_reactor_register_fd(void *cx, int fd, uint32_t events) {
    if (fd < 0) {
        errno = EBADF;
        return -1;
    }
    TepAsyncRuntime *rt = cx ? ((TepAsyncCx *)cx)->rt : tep_async_current_rt();
    if (!rt || rt->epoll_fd < 0 ||
        atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        errno = ENOSYS;
        return -1;
    }
    pthread_mutex_lock(&rt->io_mu);
    TepAsyncFdEntry *e = tep_async_fd_get_or_create_locked(rt, fd);
    if (!e) {
        pthread_mutex_unlock(&rt->io_mu);
        errno = ENOMEM;
        return -1;
    }
    int rc = tep_async_fd_update_epoll_locked(rt, e, events);
    int saved_errno = errno;
    pthread_mutex_unlock(&rt->io_mu);
    if (rc != 0) errno = saved_errno;
    return rc;
}

int tep_rt_async_reactor_wait_fd(void *cx, int fd, uint32_t events, uint64_t *ready_events_out) {
    if (fd < 0) {
        errno = EBADF;
        return -1;
    }
    TepAsyncRuntime *rt = cx ? ((TepAsyncCx *)cx)->rt : tep_async_current_rt();
    if (!rt || rt->epoll_fd < 0 ||
        atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        errno = ENOSYS;
        return -1;
    }
    int want_r = (events & (EPOLLIN | EPOLLPRI)) != 0;
    int want_w = (events & EPOLLOUT) != 0;
    uint32_t match_mask = events | EPOLLERR | EPOLLHUP | (want_r ? (uint32_t)EPOLLRDHUP : 0u);
    uint32_t consume_mask =
        (want_r ? (uint32_t)(EPOLLIN | EPOLLPRI | EPOLLRDHUP) : 0u) |
        (want_w ? (uint32_t)EPOLLOUT : 0u);

    TepAsyncWaker *old_r = NULL;
    TepAsyncWaker *old_w = NULL;
    // The context is borrowed for this entire poll. Retain only the
    // wakers actually published to the registered read and write slots.
    TepAsyncWaker *new_w = cx ? ((TepAsyncCx *)cx)->waker : NULL;

    pthread_mutex_lock(&rt->io_mu);
    TepAsyncFdEntry *e = tep_async_fd_get_or_create_locked(rt, fd);
    if (!e) {
        pthread_mutex_unlock(&rt->io_mu);
        errno = ENOMEM;
        return -1;
    }
    if (tep_async_fd_update_epoll_locked(rt, e, events) != 0) {
        int saved_errno = errno;
        pthread_mutex_unlock(&rt->io_mu);
        errno = saved_errno;
        return -1;
    }
    uint32_t hit = e->ready_events & match_mask;
    if (hit != 0) {
        e->ready_events &= ~consume_mask;
        if (want_r) {
            old_r = e->read_waker;
            e->read_waker = NULL;
        }
        if (want_w) {
            old_w = e->write_waker;
            e->write_waker = NULL;
        }
        pthread_mutex_unlock(&rt->io_mu);
        tep_rt_async_waker_drop(old_r);
        tep_rt_async_waker_drop(old_w);
        if (ready_events_out) *ready_events_out = (uint64_t)hit;
        return 1;
    }
    if (want_r) {
        old_r = e->read_waker;
        e->read_waker = new_w ? tep_async_waker_retain(new_w) : NULL;
    }
    if (want_w) {
        old_w = e->write_waker;
        e->write_waker = new_w ? tep_async_waker_retain(new_w) : NULL;
    }
    pthread_mutex_unlock(&rt->io_mu);
    tep_rt_async_waker_drop(old_r);
    tep_rt_async_waker_drop(old_w);
    return 0;
}

int tep_rt_async_reactor_deregister_fd(int fd) {
    if (fd < 0) {
        errno = EBADF;
        return -1;
    }
    TepAsyncRuntime *rt = tep_async_current_rt();
    if (!rt) {
        errno = ENOSYS;
        return -1;
    }
    TepAsyncWaker *old_r = NULL;
    TepAsyncWaker *old_w = NULL;
    TepAsyncFdEntry *removed = NULL;

    pthread_mutex_lock(&rt->io_mu);
    if (!rt->fd_buckets) {
        pthread_mutex_unlock(&rt->io_mu);
        return -1;
    }
    size_t idx = tep_async_fd_hash(rt, fd);
    TepAsyncFdEntry **link = &rt->fd_buckets[idx];
    while (*link) {
        if ((*link)->fd == fd) {
            removed = *link;
            *link = removed->next;
            tep_async_fd_unindex_token_locked(rt, removed);
            rt->fd_count--;
            if (!rt->fd_count && rt->fd_bucket_count > TEP_ASYNC_FD_BUCKETS) {
                free(rt->fd_buckets);
                rt->fd_buckets = NULL;
                rt->fd_bucket_count = TEP_ASYNC_FD_BUCKETS;
            }
            if (removed->in_epoll && rt->epoll_fd >= 0) {
                tep_reactor_delete(rt->epoll_fd, fd);
            }
            old_r = removed->read_waker;
            old_w = removed->write_waker;
            removed->read_waker = NULL;
            removed->write_waker = NULL;
            break;
        }
        link = &(*link)->next;
    }
    pthread_mutex_unlock(&rt->io_mu);

    tep_rt_async_waker_drop(old_r);
    tep_rt_async_waker_drop(old_w);
    free(removed);
    return removed ? 0 : -1;
}

static void tep_async_poll_reactor(TepAsyncRuntime *rt, int timeout_ms) {
    TepReadyEvent events[TEP_ASYNC_EPOLL_BATCH];
    int n = 0;
    do {
        n = tep_reactor_wait(rt->epoll_fd, events, TEP_ASYNC_EPOLL_BATCH, timeout_ms);
    } while (n < 0 && errno == EINTR);
    if (n <= 0) return;

    TepAsyncWaker *local_stack[64];
    TepAsyncWaker **to_wake = local_stack;
    size_t cap = 64;
    size_t count = 0;

#ifndef __APPLE__
    int saw_wake = 0;
    for (int i = 0; i < n; i++) {
        if (events[i].data.u64 == 0) {
            saw_wake = 1;
            break;
        }
    }
    if (saw_wake) tep_async_eventfd_drain(rt->wake_fd);
#endif

    pthread_mutex_lock(&rt->io_mu);
    for (int i = 0; i < n; i++) {
        uint64_t token = events[i].data.u64;
        if (token == 0) continue;
        TepAsyncFdEntry *e = tep_async_fd_find_by_token_locked(rt, token);
        if (!e) continue;
        uint32_t ev = events[i].events;
        e->ready_events |= ev;
        uint32_t r_mask = EPOLLIN | EPOLLPRI | EPOLLERR | EPOLLHUP | EPOLLRDHUP;
        uint32_t w_mask = EPOLLOUT | EPOLLERR | EPOLLHUP;
        TepAsyncWaker *w1 = NULL;
        TepAsyncWaker *w2 = NULL;
        if ((ev & r_mask) && e->read_waker) {
            w1 = e->read_waker;
            e->read_waker = NULL;
        }
        if ((ev & w_mask) && e->write_waker) {
            w2 = e->write_waker;
            e->write_waker = NULL;
        }
        TepAsyncWaker *pair[2] = {w1, w2};
        for (int k = 0; k < 2; k++) {
            if (!pair[k]) continue;
            if (count == cap) {
                size_t new_cap = cap * 2;
                TepAsyncWaker **next = (to_wake == local_stack)
                                           ? (TepAsyncWaker **)malloc(new_cap * sizeof(*next))
                                           : (TepAsyncWaker **)realloc(to_wake,
                                                                       new_cap * sizeof(*next));
                if (!next) {
                    pthread_mutex_unlock(&rt->io_mu);
                    tep_rt_async_waker_wake(pair[k]);
                    tep_rt_async_waker_drop(pair[k]);
                    pthread_mutex_lock(&rt->io_mu);
                    continue;
                }
                if (to_wake == local_stack) memcpy(next, local_stack, count * sizeof(*next));
                to_wake = next;
                cap = new_cap;
            }
            to_wake[count++] = pair[k];
        }
    }
    pthread_mutex_unlock(&rt->io_mu);

    for (size_t i = 0; i < count; i++) {
        tep_rt_async_waker_wake(to_wake[i]);
        tep_rt_async_waker_drop(to_wake[i]);
    }
    if (to_wake != local_stack) free(to_wake);
}

// ---------------------------------------------------------------------------
#endif
// Lazy bounded blocking-I/O helper worker pool
// ---------------------------------------------------------------------------

static void *tep_async_blocking_worker(void *arg) {
    TepAsyncRuntime *rt = (TepAsyncRuntime *)arg;
    for (;;) {
        pthread_mutex_lock(&rt->pool_mu);
        while (!rt->pool_head && !rt->pool_stop) {
            pthread_cond_wait(&rt->pool_cv, &rt->pool_mu);
        }
        TepAsyncBlockingJob *job = rt->pool_head;
        // Shutdown owns the pending queue. Do not start new side effects.
        if (rt->pool_stop) {
            pthread_mutex_unlock(&rt->pool_mu);
            return NULL;
        }
        rt->pool_head = job->next;
        if (!rt->pool_head) rt->pool_tail = NULL;
        pthread_mutex_unlock(&rt->pool_mu);

        if (job->fn) job->fn(job->arg);
        if (job->waker) {
            tep_rt_async_waker_wake(job->waker);
            tep_rt_async_waker_drop(job->waker);
        }
        if (job->cleanup_fn) job->cleanup_fn(job->arg);
        free(job);
    }
}

int tep_rt_async_submit_blocking(void (*fn)(void *arg), void *arg,
                                 void (*cleanup_fn)(void *arg), void *waker) {
    TepAsyncRuntime *rt = tep_async_current_rt();
    if (!rt) {
        if (fn) fn(arg);
        if (waker) {
            tep_rt_async_waker_wake(waker);
            tep_rt_async_waker_drop(waker);
        }
        if (cleanup_fn) cleanup_fn(arg);
        return 0;
    }
    TepAsyncBlockingJob *job = (TepAsyncBlockingJob *)calloc(1, sizeof(*job));
    if (!job) {
        if (cleanup_fn) cleanup_fn(arg);
        tep_rt_async_waker_drop(waker);
        errno = ENOMEM;
        return -1;
    }
    job->fn = fn;
    job->arg = arg;
    job->cleanup_fn = cleanup_fn;
    job->waker = (TepAsyncWaker *)waker;

    pthread_mutex_lock(&rt->pool_mu);
    if (rt->pool_stop || atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        pthread_mutex_unlock(&rt->pool_mu);
        if (cleanup_fn) cleanup_fn(arg);
        tep_rt_async_waker_drop(waker);
        free(job);
        errno = ECANCELED;
        return -1;
    }
    if (!rt->pool_started) {
        int started = 0;
        for (int i = 0; i < TEP_ASYNC_BLOCKING_WORKERS; i++) {
            if (pthread_create(&rt->pool_threads[i], NULL, tep_async_blocking_worker, rt) == 0) {
                started++;
            } else {
                break;
            }
        }
        if (started == 0) {
            pthread_mutex_unlock(&rt->pool_mu);
            free(job);
            if (fn) fn(arg);
            if (waker) {
                tep_rt_async_waker_wake(waker);
                tep_rt_async_waker_drop(waker);
            }
            if (cleanup_fn) cleanup_fn(arg);
            return 0;
        }
        rt->pool_started = started;
    }
    job->next = NULL;
    if (rt->pool_tail) {
        rt->pool_tail->next = job;
    } else {
        rt->pool_head = job;
    }
    rt->pool_tail = job;
    pthread_cond_signal(&rt->pool_cv);
    pthread_mutex_unlock(&rt->pool_mu);
    return 0;
}

// ---------------------------------------------------------------------------
// Multi-threaded worker and reactor threads
// ---------------------------------------------------------------------------

static void *tep_async_mt_worker(void *arg) {
    TepAsyncRuntime *rt = (TepAsyncRuntime *)arg;
    tep_async_set_current_rt(rt);
    for (;;) {
        pthread_mutex_lock(&rt->queue_mu);
        while (!rt->q_head && !atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
            pthread_cond_wait(&rt->queue_cv, &rt->queue_mu);
        }
        if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire) && !rt->q_head) {
            pthread_mutex_unlock(&rt->queue_mu);
            break;
        }
        TepAsyncTask *task = tep_async_pop_task_locked(rt);
        pthread_mutex_unlock(&rt->queue_mu);
        if (task) {
            tep_async_run_task(rt, task);
        }
    }
    tep_async_set_current_rt(NULL);
    return NULL;
}

static void *tep_async_mt_reactor(void *arg) {
    TepAsyncRuntime *rt = (TepAsyncRuntime *)arg;
    tep_async_set_current_rt(rt);
    while (!atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        atomic_store_explicit(&rt->wake_pending, 0, memory_order_seq_cst);
        if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) break;
        (void)tep_async_fire_timers(rt);
        int timeout_ms = tep_async_next_timeout_ms(rt);
        if (timeout_ms == 0) continue;
        tep_async_poll_reactor(rt, timeout_ms);
    }
    tep_async_set_current_rt(NULL);
    return NULL;
}

// ---------------------------------------------------------------------------
// Runtime creation, block_on, shutdown, and drop
// ---------------------------------------------------------------------------

static TepAsyncRuntime *tep_async_rt_create(int multi_thread, size_t workers) {
    TepAsyncRuntime *rt = (TepAsyncRuntime *)calloc(1, sizeof(*rt));
    if (!rt) tep_async_panic("runtime allocation failed");
    atomic_init(&rt->user_refs, 1);
    atomic_init(&rt->core_refs, 1);
    atomic_init(&rt->shutting_down, 0);
    atomic_init(&rt->wake_pending, 0);
    atomic_init(&rt->has_reactor_sources, 0);
    atomic_init(&rt->q_len, 0);
    rt->multi_thread = multi_thread ? 1 : 0;
#ifndef _WIN32
    rt->epoll_fd = -1;
    rt->wake_fd = -1;
#endif

    if (pthread_mutex_init(&rt->life_mu, NULL) != 0 ||
        pthread_mutex_init(&rt->tasks_mu, NULL) != 0 ||
        pthread_mutex_init(&rt->queue_mu, NULL) != 0 ||
        pthread_cond_init(&rt->queue_cv, NULL) != 0 ||
        pthread_mutex_init(&rt->timer_mu, NULL) != 0 ||
        pthread_mutex_init(&rt->io_mu, NULL) != 0 ||
        pthread_mutex_init(&rt->pool_mu, NULL) != 0 ||
        pthread_cond_init(&rt->pool_cv, NULL) != 0) {
        tep_async_panic("runtime mutex/condvar initialization failed");
    }

#ifdef _WIN32
    rt->wake_fd = CreateIoCompletionPort(INVALID_HANDLE_VALUE, NULL, 0, 1);
    if (!rt->wake_fd) tep_async_panic("completion port creation failed");
#else
    rt->fd_bucket_count = TEP_ASYNC_FD_BUCKETS;

#ifdef __APPLE__
    rt->epoll_fd = tep_kqueue_open();
    if (rt->epoll_fd < 0) tep_async_panic("kqueue creation failed");
    rt->wake_fd = rt->epoll_fd;
#else
    rt->epoll_fd = epoll_create1(EPOLL_CLOEXEC);
    if (rt->epoll_fd < 0) tep_async_panic("epoll_create1 failed");
    rt->wake_fd = eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC);
    if (rt->wake_fd < 0) tep_async_panic("eventfd failed");

    struct epoll_event ev;
    memset(&ev, 0, sizeof(ev));
    ev.events = EPOLLIN;
    ev.data.u64 = 0; // sentinel for wake_fd
    if (epoll_ctl(rt->epoll_fd, EPOLL_CTL_ADD, rt->wake_fd, &ev) != 0) {
        tep_async_panic("epoll_ctl wake_fd failed");
    }
#endif
#endif

    if (rt->multi_thread) {
        if (workers == 0) {
            long n = tep_online_cpus();
            workers = (n > 0) ? (size_t)n : 2;
        }
        if (workers > TEP_ASYNC_MAX_WORKERS) workers = TEP_ASYNC_MAX_WORKERS;
        rt->workers = (pthread_t *)calloc(workers, sizeof(*rt->workers));
        if (!rt->workers) tep_async_panic("worker array allocation failed");
        rt->worker_count = workers;
        for (size_t i = 0; i < workers; i++) {
            if (pthread_create(&rt->workers[i], NULL, tep_async_mt_worker, rt) != 0) {
                tep_async_panic("worker thread creation failed");
            }
            rt->workers_started++;
        }
        if (pthread_create(&rt->reactor_thread, NULL, tep_async_mt_reactor, rt) != 0) {
            tep_async_panic("reactor thread creation failed");
        }
        rt->reactor_started = 1;
    }
    return rt;
}

void *tep_rt_async_rt_current_thread(void) {
    return tep_async_rt_create(0, 1);
}

void *tep_rt_async_rt_multi_thread(size_t workers) {
    return tep_async_rt_create(1, workers);
}

void tep_rt_async_rt_shutdown(void *rt_ptr) {
    if (!rt_ptr) return;
    TepAsyncRuntime *rt = (TepAsyncRuntime *)rt_ptr;
    pthread_mutex_lock(&rt->life_mu);
    if (rt->shutdown_done) {
        pthread_mutex_unlock(&rt->life_mu);
        return;
    }
    rt->shutdown_done = 1;
    atomic_store_explicit(&rt->shutting_down, 1, memory_order_seq_cst);

    pthread_mutex_lock(&rt->queue_mu);
    pthread_cond_broadcast(&rt->queue_cv);
    pthread_mutex_unlock(&rt->queue_mu);

    tep_reactor_signal(rt->wake_fd);

    pthread_mutex_lock(&rt->pool_mu);
    rt->pool_stop = 1;
    pthread_cond_broadcast(&rt->pool_cv);
    pthread_mutex_unlock(&rt->pool_mu);

    int reactor_started = rt->reactor_started;
    rt->reactor_started = 0;
    int workers_started = rt->workers_started;
    rt->workers_started = 0;
    int pool_started = rt->pool_started;
    rt->pool_started = 0;
    pthread_mutex_unlock(&rt->life_mu);

    // Join threads without holding life_mu (actually shutdown_done stops re-entry).
    if (reactor_started) pthread_join(rt->reactor_thread, NULL);
    for (int i = 0; i < workers_started; i++) pthread_join(rt->workers[i], NULL);
    for (int i = 0; i < pool_started; i++) pthread_join(rt->pool_threads[i], NULL);

    // Drain unstarted blocking jobs (if any).
    TepAsyncBlockingJob *job = NULL;
    pthread_mutex_lock(&rt->pool_mu);
    job = rt->pool_head;
    rt->pool_head = NULL;
    rt->pool_tail = NULL;
    pthread_mutex_unlock(&rt->pool_mu);
    while (job) {
        TepAsyncBlockingJob *next = job->next;
        if (job->cleanup_fn) job->cleanup_fn(job->arg);
        tep_rt_async_waker_drop(job->waker);
        free(job);
        job = next;
    }

    // Drain ready queue.
    for (;;) {
        pthread_mutex_lock(&rt->queue_mu);
        TepAsyncTask *t = tep_async_pop_task_locked(rt);
        pthread_mutex_unlock(&rt->queue_mu);
        if (!t) break;
        (void)atomic_fetch_and_explicit(&t->state, ~TEP_ASYNC_TASK_QUEUED, memory_order_acq_rel);
        tep_async_task_release(t);
    }

    // Cancel and drop all remaining active task futures on this thread.
    for (;;) {
        TepAsyncTask *t = NULL;
        pthread_mutex_lock(&rt->tasks_mu);
        t = rt->active_head;
        if (t) {
            rt->active_head = t->active_next;
            if (rt->active_head) {
                rt->active_head->active_prev = NULL;
            } else {
                rt->active_tail = NULL;
            }
            t->active_prev = NULL;
            t->active_next = NULL;
            t->in_active = 0;
        }
        pthread_mutex_unlock(&rt->tasks_mu);
        if (!t) break;
        tep_async_task_finish(t, TEP_ASYNC_TASK_CANCELLED, 0);
    }

    // Drain timer heap.
    for (;;) {
        TepAsyncTimer *tm = NULL;
        TepAsyncWaker *wk = NULL;
        pthread_mutex_lock(&rt->timer_mu);
        if (rt->timer_len > 0) {
            tm = rt->timers[--rt->timer_len];
            tm->heap_idx = SIZE_MAX;
            tm->cancelled = 1;
            wk = tm->waker;
            tm->waker = NULL;
        }
        pthread_mutex_unlock(&rt->timer_mu);
        if (!tm) break;
        tep_rt_async_waker_drop(wk);
        tep_async_timer_release(tm);
    }

#ifndef _WIN32
    // Drain reactor fd entries.
    for (size_t i = 0; i < rt->fd_bucket_count; i++) {
        for (;;) {
            TepAsyncFdEntry *e = NULL;
            TepAsyncWaker *wr = NULL;
            TepAsyncWaker *ww = NULL;
            pthread_mutex_lock(&rt->io_mu);
            if (!rt->fd_buckets) {
                pthread_mutex_unlock(&rt->io_mu);
                return;
            }
            e = rt->fd_buckets[i];
            if (e) {
                rt->fd_buckets[i] = e->next;
                tep_async_fd_unindex_token_locked(rt, e);
                rt->fd_count--;
                if (e->in_epoll && rt->epoll_fd >= 0) {
                    tep_reactor_delete(rt->epoll_fd, e->fd);
                }
                wr = e->read_waker;
                ww = e->write_waker;
                e->read_waker = NULL;
                e->write_waker = NULL;
            }
            pthread_mutex_unlock(&rt->io_mu);
            if (!e) break;
            tep_rt_async_waker_drop(wr);
            tep_rt_async_waker_drop(ww);
            free(e);
        }
    }
#endif
}

void tep_rt_async_rt_drop(void *rt_ptr) {
    if (!rt_ptr) return;
    TepAsyncRuntime *rt = (TepAsyncRuntime *)rt_ptr;
    if (atomic_fetch_sub_explicit(&rt->user_refs, 1, memory_order_acq_rel) == 1) {
        tep_rt_async_rt_shutdown(rt);
        tep_async_rt_release_core(rt);
    }
}

void tep_rt_async_rt_block_on(void *rt_ptr, void *state, const void *const *vtable, void *out) {
    if (!rt_ptr) tep_async_panic("invalid runtime");
    if (!state || !vtable) tep_async_panic("invalid future");
    TepAsyncRuntime *rt = (TepAsyncRuntime *)rt_ptr;
    if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        tep_async_panic("runtime is shut down");
    }

    TepAsyncRootWaiter *root = (TepAsyncRootWaiter *)calloc(1, sizeof(*root));
    if (!root) tep_async_panic("root waiter allocation failed");
    atomic_init(&root->waker.refs, 1);
    root->rt = tep_async_rt_retain_core(rt);
    root->multi_thread = rt->multi_thread;
    atomic_init(&root->notified, 1);
    atomic_init(&root->done, 0);
    if (root->multi_thread) {
        if (pthread_mutex_init(&root->mu, NULL) != 0 ||
            pthread_cond_init(&root->cv, NULL) != 0) {
            tep_async_panic("root waiter init failed");
        }
    }

    root->waker.kind = TEP_ASYNC_WAKER_ROOT;
    TepAsyncCx cx = {&root->waker, rt, 0};
    TepAsyncFuture root_fut = {state, vtable};
    TepAsyncRuntime *prev_rt = tep_async_current_rt();
    tep_async_set_current_rt(rt);

    if (rt->multi_thread) {
        for (;;) {
            pthread_mutex_lock(&root->mu);
            while (!cx.yielded && !atomic_load_explicit(&root->notified, memory_order_acquire)) {
                pthread_cond_wait(&root->cv, &root->mu);
            }
            cx.yielded = 0;
            atomic_store_explicit(&root->notified, 0, memory_order_release);
            pthread_mutex_unlock(&root->mu);

            if (tep_async_future_poll(&root_fut, &cx, out)) break;
        }
    } else {
        unsigned root_turns = 0;
        for (;;) {
            if ((cx.yielded && !atomic_load_explicit(&root->notified, memory_order_acquire)) ||
                atomic_exchange_explicit(&root->notified, 0, memory_order_acq_rel)) {
                cx.yielded = 0;
                if (tep_async_future_poll(&root_fut, &cx, out)) break;
            }

            // Drain one bounded batch of queued tasks so yield_now() loops
            // cannot starve timers, epoll events, or the root future.
            size_t budget = atomic_load_explicit(&rt->q_len, memory_order_acquire);
            for (size_t i = 0; i < budget; i++) {
                pthread_mutex_lock(&rt->queue_mu);
                TepAsyncTask *task = tep_async_pop_task_locked(rt);
                pthread_mutex_unlock(&rt->queue_mu);
                if (!task) break;
                tep_async_run_task(rt, task);
                if (cx.yielded || atomic_load_explicit(&root->notified, memory_order_acquire)) break;
            }

            if (cx.yielded || atomic_load_explicit(&root->notified, memory_order_acquire)) {
                // A self-waking root could bypass the reactor indefinitely.
                // Keep the usual root/child turn order and never park here.
                if (++root_turns == TEP_ASYNC_ROOT_BUDGET) {
                    root_turns = 0;
                    if (!atomic_load_explicit(&rt->has_reactor_sources, memory_order_acquire)) continue;
                    (void)tep_async_fire_timers(rt);
                    pthread_mutex_lock(&rt->io_mu);
                    int has_io = rt->fd_count != 0;
                    pthread_mutex_unlock(&rt->io_mu);
                    if (has_io) tep_async_poll_reactor(rt, 0);
                }
                continue;
            }
            root_turns = 0;
            // Arm the reactor only if we might sleep. Recheck every event
            // source after clearing the signal to avoid missing concurrent wakes.
            atomic_store_explicit(&rt->wake_pending, 0, memory_order_seq_cst);
            if (tep_async_fire_timers(rt)) continue;
            if (atomic_load_explicit(&root->notified, memory_order_acquire)) continue;

            pthread_mutex_lock(&rt->queue_mu);
            size_t remaining = atomic_load_explicit(&rt->q_len, memory_order_relaxed);
            pthread_mutex_unlock(&rt->queue_mu);
            int timeout_ms = (remaining > 0) ? 0 : tep_async_next_timeout_ms(rt);
            tep_async_poll_reactor(rt, timeout_ms);
        }
    }

    atomic_store_explicit(&root->done, 1, memory_order_release);
    tep_async_future_drop(&root_fut);
    tep_async_set_current_rt(prev_rt);
    tep_async_root_release(root);
}

void tep_rt_async_block_on(void *state, const void *const *vtable, void *out) {
    if (!state || !vtable) tep_async_panic("invalid future");
    TepAsyncRuntime *rt = (TepAsyncRuntime *)tep_rt_async_rt_current_thread();
    tep_rt_async_rt_block_on(rt, state, vtable, out);
    tep_rt_async_rt_drop(rt);
}

// ---------------------------------------------------------------------------
// Task spawning, join future, cancel, detach
// ---------------------------------------------------------------------------

static TepAsyncTask *tep_async_spawn_impl(TepAsyncRuntime *rt, int local_only, void *state,
                                          const void *const *vtable, size_t out_size,
                                          size_t out_align, TepDropFn out_drop_fn) {
    if (!rt) rt = tep_async_current_rt();
    if (!rt) tep_async_panic("spawn requires an active async runtime");
    if (local_only && rt->multi_thread) {
        tep_async_panic("spawn_local requires a current_thread runtime");
    }
    if (!state || !vtable) tep_async_panic("invalid future");

    if (atomic_load_explicit(&rt->shutting_down, memory_order_acquire)) {
        TepAsyncFuture tmp = {state, vtable};
        tep_async_future_drop(&tmp);
        tep_async_panic("cannot spawn on a shut-down runtime");
    }

    // Result storage has the task's lifetime. Use trailing space whenever
    // the task's alignment already suffices. Keep over-aligned storage separate.
    size_t extra = out_size && tep_async_norm_align(out_align) <= _Alignof(TepAsyncTask)
                       ? out_size : 0;
    if (extra > SIZE_MAX - sizeof(TepAsyncTask)) tep_async_panic("allocation size overflow");
    TepAsyncTask *task = (TepAsyncTask *)calloc(1, sizeof(*task) + extra);
    if (!task) tep_async_panic("task allocation failed");
    atomic_init(&task->waker.refs, 3); // handle, active list and first queue entry
    task->waker.kind = TEP_ASYNC_WAKER_TASK;
    atomic_init(&task->state, TEP_ASYNC_TASK_QUEUED);
    task->rt = tep_async_rt_retain_core(rt);
    atomic_init(&task->join_waker, NULL);
    task->fut.state = state;
    task->fut.vtable = vtable;
    task->out_size = out_size;
    task->out_drop_fn = out_drop_fn;
    if (extra) {
        task->inline_output = 1;
        task->out_buf = (unsigned char *)(task + 1);
    } else if (out_size > 0) {
        task->out_buf = (unsigned char *)tep_async_alloc_aligned(out_size, out_align);
    }

    tep_async_active_add(rt, task);
    tep_async_enqueue_task(rt, task);
    return task;
}

void *tep_rt_async_spawn(void *rt, void *state, const void *const *vtable, size_t out_size,
                         size_t out_align, TepDropFn out_drop_fn) {
    return tep_async_spawn_impl((TepAsyncRuntime *)rt, 0, state, vtable, out_size, out_align,
                                out_drop_fn);
}

void *tep_rt_async_spawn_local(void *rt, void *state, const void *const *vtable, size_t out_size,
                               size_t out_align, TepDropFn out_drop_fn) {
    return tep_async_spawn_impl((TepAsyncRuntime *)rt, 1, state, vtable, out_size, out_align,
                                out_drop_fn);
}

void tep_rt_async_task_cancel(void *task_ptr) {
    if (!task_ptr) return;
    TepAsyncTask *task = (TepAsyncTask *)task_ptr;
    unsigned st = atomic_fetch_or_explicit(&task->state, TEP_ASYNC_TASK_CANCELLED,
                                           memory_order_acq_rel);
    if (st & (TEP_ASYNC_TASK_DONE | TEP_ASYNC_TASK_CANCELLED)) return;
    if (st & (TEP_ASYNC_TASK_POLLING | TEP_ASYNC_TASK_QUEUED)) return;
    // Task was idle: enqueue so its future drops cleanly on the owning executor.
    for (;;) {
        unsigned cur = atomic_load_explicit(&task->state, memory_order_acquire);
        if (cur & (TEP_ASYNC_TASK_DONE | TEP_ASYNC_TASK_POLLING | TEP_ASYNC_TASK_QUEUED)) return;
        if (atomic_compare_exchange_weak_explicit(&task->state, &cur,
                                                  cur | TEP_ASYNC_TASK_QUEUED,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            tep_async_enqueue_task(task->rt, tep_async_task_retain(task));
            return;
        }
    }
}

int tep_rt_async_task_is_finished(void *task_ptr) {
    if (!task_ptr) return 1;
    TepAsyncTask *task = (TepAsyncTask *)task_ptr;
    unsigned st = atomic_load_explicit(&task->state, memory_order_acquire);
    return (st & TEP_ASYNC_TASK_CLEANED) != 0;
}

void tep_rt_async_task_detach_drop(void *task_ptr) {
    if (!task_ptr) return;
    TepAsyncTask *task = (TepAsyncTask *)task_ptr;
    tep_async_task_release(task);
}

// Join consumes the unique handle and its future is polled exclusively.
// No other thread can install a waker during drop. The exchange transfers
// the last registration to either drop or finish, never both.
static void tep_async_join_task_drop(void *raw) {
    TepAsyncTask *task = (TepAsyncTask *)raw;
    if (atomic_load_explicit(&task->join_waker, memory_order_acquire)) {
        tep_rt_async_waker_drop(atomic_exchange_explicit(&task->join_waker, NULL,
                                                        memory_order_acq_rel));
    }
    tep_async_task_release(task);
}

static uint8_t tep_async_join_task_poll(void *raw, void *cx, void *out) {
    TepAsyncTask *task = (TepAsyncTask *)raw;
    unsigned st = atomic_load_explicit(&task->state, memory_order_acquire);
    if (!(st & (TEP_ASYNC_TASK_DONE | TEP_ASYNC_TASK_CANCELLED))) {
        // Register before rechecking. If finish wins the exchange it
        // publishes DONE to this thread. Otherwise it takes our waker.
        TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
        tep_rt_async_waker_drop(atomic_exchange_explicit(&task->join_waker, wk,
                                                        memory_order_acq_rel));
        st = atomic_load_explicit(&task->state, memory_order_acquire);
    }
    if (st & TEP_ASYNC_TASK_DONE) {
        if (task->output_consumed) tep_async_panic("task output already consumed");
        task->output_consumed = 1;
        if (task->out_size > 0 && out) memcpy(out, task->out_buf, task->out_size);
        return 1;
    }
    if (st & TEP_ASYNC_TASK_CANCELLED) tep_async_panic("task was cancelled");
    return 0;
}

static const void *const tep_async_join_task_vtable[2] = {
    (const void *)tep_async_join_task_drop,
    (const void *)tep_async_join_task_poll,
};

void tep_rt_async_task_join_new(void *task_ptr, size_t out_size, TepAsyncFuture *out_fut) {
    if (!task_ptr || !out_fut) tep_async_panic("invalid task join");
    TepAsyncTask *task = (TepAsyncTask *)task_ptr;
    if (out_size != task->out_size) tep_async_panic("invalid task output size");
    out_fut->state = task;
    out_fut->vtable = tep_async_join_task_vtable;
}

// ---------------------------------------------------------------------------
// yield_now, sleep_ms, sleep_ns, timeout_ms
// ---------------------------------------------------------------------------

typedef struct TepAsyncYieldState {
    int yielded;
} TepAsyncYieldState;

static void tep_async_yield_drop(void *raw) {
    free(raw);
}

// A synchronous poll borrows its context. Coalesce self-wakes into the
// Pending transition. A task still goes to the FIFO tail. Escaping wakers
// only see the separately retained owner and use the atomic wake protocol.
uint8_t tep_rt_async_yield(void *cx) {
    if (!cx) return 1;
    ((TepAsyncCx *)cx)->yielded = 1;
    return 0;
}

static uint8_t tep_async_yield_poll(void *raw, void *cx, void *out) {
    (void)out;
    TepAsyncYieldState *s = (TepAsyncYieldState *)raw;
    if (s->yielded || !cx) return 1;
    s->yielded = 1;
    return tep_rt_async_yield(cx);
}

static const void *const tep_async_yield_vtable[2] = {
    (const void *)tep_async_yield_drop,
    (const void *)tep_async_yield_poll,
};

void tep_rt_async_yield_now_new(TepAsyncFuture *out_fut) {
    TepAsyncYieldState *s = (TepAsyncYieldState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("yield_now allocation failed");
    out_fut->state = s;
    out_fut->vtable = tep_async_yield_vtable;
}

typedef struct TepAsyncSleepState {
    uint64_t duration_ns;
    uint64_t deadline_ns;
    int started;
    TepAsyncRuntime *rt;
    TepAsyncTimer *timer;
} TepAsyncSleepState;

static void tep_async_sleep_drop(void *raw) {
    TepAsyncSleepState *s = (TepAsyncSleepState *)raw;
    if (s->timer) {
        tep_async_timer_cancel(s->rt, s->timer);
        s->timer = NULL;
    }
    tep_async_rt_release_core(s->rt);
    s->rt = NULL;
    free(s);
}

static uint8_t tep_async_sleep_poll(void *raw, void *cx, void *out) {
    (void)out;
    TepAsyncSleepState *s = (TepAsyncSleepState *)raw;
    if (s->duration_ns == 0) return 1;
    if (!s->started) {
        s->started = 1;
        uint64_t now = tep_async_now_ns();
        s->deadline_ns = tep_async_add_sat(now, s->duration_ns);
        TepAsyncRuntime *rt = cx ? ((TepAsyncCx *)cx)->rt : tep_async_current_rt();
        if (!rt) {
            // Standalone fallback if polled directly outside any runtime.
            struct timespec req;
            req.tv_sec = (time_t)(s->duration_ns / 1000000000ULL);
            req.tv_nsec = (long)(s->duration_ns % 1000000000ULL);
            while (nanosleep(&req, &req) == -1 && errno == EINTR) {}
            return 1;
        }
        s->rt = tep_async_rt_retain_core(rt);
        TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
        s->timer = tep_async_timer_schedule(rt, s->deadline_ns, wk);
        return 0;
    }
    if (tep_async_timer_is_fired(s->rt, s->timer) || tep_async_now_ns() >= s->deadline_ns) {
        return 1;
    }
    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    tep_async_timer_update_waker(s->rt, s->timer, wk);
    return 0;
}

static const void *const tep_async_sleep_vtable[2] = {
    (const void *)tep_async_sleep_drop,
    (const void *)tep_async_sleep_poll,
};

void tep_rt_async_sleep_ns_new(uint64_t ns, TepAsyncFuture *out_fut) {
    TepAsyncSleepState *s = (TepAsyncSleepState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("sleep allocation failed");
    s->duration_ns = ns;
    out_fut->state = s;
    out_fut->vtable = tep_async_sleep_vtable;
}

void tep_rt_async_sleep_ms_new(uint64_t ms, TepAsyncFuture *out_fut) {
    uint64_t ns = (ms > UINT64_MAX / 1000000ULL) ? UINT64_MAX : ms * 1000000ULL;
    tep_rt_async_sleep_ns_new(ns, out_fut);
}

typedef struct TepAsyncTimeoutState {
    uint64_t duration_ns;
    uint64_t deadline_ns;
    int started;
    TepAsyncRuntime *rt;
    TepAsyncTimer *timer;
    TepAsyncFuture inner;
    size_t ok_offset;
    uint8_t has_val;
} TepAsyncTimeoutState;

static void tep_async_timeout_drop(void *raw) {
    TepAsyncTimeoutState *s = (TepAsyncTimeoutState *)raw;
    if (s->timer) {
        tep_async_timer_cancel(s->rt, s->timer);
        s->timer = NULL;
    }
    tep_async_future_drop(&s->inner);
    tep_async_rt_release_core(s->rt);
    s->rt = NULL;
    free(s);
}

static uint8_t tep_async_timeout_poll(void *raw, void *cx, void *out) {
    TepAsyncTimeoutState *s = (TepAsyncTimeoutState *)raw;
    unsigned char *dst = (unsigned char *)out;
    void *ok_ptr = (dst && s->has_val) ? (dst + s->ok_offset) : NULL;

    // Always poll the inner future first so already-ready values win ties.
    if (tep_async_future_poll(&s->inner, cx, ok_ptr)) {
        if (s->timer) {
            tep_async_timer_cancel(s->rt, s->timer);
            s->timer = NULL;
        }
        tep_async_future_drop(&s->inner);
        if (dst) dst[0] = 0; // Result.Ok
        return 1;
    }

    if (s->duration_ns == 0) {
        tep_async_future_drop(&s->inner);
        if (dst) dst[0] = 1; // Result.Err(TimeoutError.Elapsed)
        return 1;
    }

    if (!s->started) {
        s->started = 1;
        uint64_t now = tep_async_now_ns();
        s->deadline_ns = tep_async_add_sat(now, s->duration_ns);
        TepAsyncRuntime *rt = cx ? ((TepAsyncCx *)cx)->rt : tep_async_current_rt();
        if (!rt) {
            tep_async_future_drop(&s->inner);
            if (dst) dst[0] = 1;
            return 1;
        }
        s->rt = tep_async_rt_retain_core(rt);
        TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
        s->timer = tep_async_timer_schedule(rt, s->deadline_ns, wk);
        return 0;
    }

    if (tep_async_timer_is_fired(s->rt, s->timer) || tep_async_now_ns() >= s->deadline_ns) {
        if (s->timer) {
            tep_async_timer_cancel(s->rt, s->timer);
            s->timer = NULL;
        }
        tep_async_future_drop(&s->inner);
        if (dst) dst[0] = 1; // Result.Err(TimeoutError.Elapsed)
        return 1;
    }

    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    tep_async_timer_update_waker(s->rt, s->timer, wk);
    return 0;
}

static const void *const tep_async_timeout_vtable[2] = {
    (const void *)tep_async_timeout_drop,
    (const void *)tep_async_timeout_poll,
};

void tep_rt_async_timeout_ms_new(uint64_t ms, void *state, const void *const *vtable,
                                 size_t ok_offset, uint8_t has_val, TepAsyncFuture *out_fut) {
    if (!state || !vtable || !out_fut) tep_async_panic("invalid timeout future");
    TepAsyncTimeoutState *s = (TepAsyncTimeoutState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("timeout allocation failed");
    s->duration_ns = (ms > UINT64_MAX / 1000000ULL) ? UINT64_MAX : ms * 1000000ULL;
    s->inner.state = state;
    s->inner.vtable = vtable;
    s->ok_offset = ok_offset;
    s->has_val = has_val;
    out_fut->state = s;
    out_fut->vtable = tep_async_timeout_vtable;
}

// ---------------------------------------------------------------------------
// join2, join_all, select2
// ---------------------------------------------------------------------------

typedef struct TepAsyncJoin2State {
    TepAsyncFuture a;
    TepAsyncFuture b;
    unsigned char *a_buf;
    unsigned char *b_buf;
    size_t a_size, b_size;
    size_t a_offset, b_offset;
    uint8_t a_has_val, b_has_val;
    TepDropFn a_drop_fn, b_drop_fn;
    int a_done, b_done;
    int moved_out;
} TepAsyncJoin2State;

static void tep_async_join2_drop(void *raw) {
    TepAsyncJoin2State *s = (TepAsyncJoin2State *)raw;
    tep_async_future_drop(&s->a);
    tep_async_future_drop(&s->b);
    if (!s->moved_out) {
        if (s->a_done && s->a_drop_fn && s->a_buf) s->a_drop_fn(s->a_buf);
        if (s->b_done && s->b_drop_fn && s->b_buf) s->b_drop_fn(s->b_buf);
    }
    free(s->a_buf);
    free(s->b_buf);
    free(s);
}

static uint8_t tep_async_join2_poll(void *raw, void *cx, void *out) {
    TepAsyncJoin2State *s = (TepAsyncJoin2State *)raw;
    if (!s->a_done) {
        void *dst = s->a_has_val ? s->a_buf : NULL;
        if (tep_async_future_poll(&s->a, cx, dst)) {
            s->a_done = 1;
            tep_async_future_drop(&s->a);
        }
    }
    if (!s->b_done) {
        void *dst = s->b_has_val ? s->b_buf : NULL;
        if (tep_async_future_poll(&s->b, cx, dst)) {
            s->b_done = 1;
            tep_async_future_drop(&s->b);
        }
    }
    if (!s->a_done || !s->b_done) return 0;
    unsigned char *dst = (unsigned char *)out;
    if (dst) {
        if (s->a_has_val && s->a_size > 0) memcpy(dst + s->a_offset, s->a_buf, s->a_size);
        if (s->b_has_val && s->b_size > 0) memcpy(dst + s->b_offset, s->b_buf, s->b_size);
        s->moved_out = 1;
    } else if (!s->a_has_val && !s->b_has_val) {
        s->moved_out = 1;
    }
    return 1;
}

static const void *const tep_async_join2_vtable[2] = {
    (const void *)tep_async_join2_drop,
    (const void *)tep_async_join2_poll,
};

void tep_rt_async_join2_new(void *a_state, const void *const *a_vtable, size_t a_size,
                            size_t a_align, TepDropFn a_drop_fn, void *b_state,
                            const void *const *b_vtable, size_t b_size, size_t b_align,
                            TepDropFn b_drop_fn, size_t a_offset, size_t b_offset,
                            uint8_t a_has_val, uint8_t b_has_val, TepAsyncFuture *out_fut) {
    if (!a_state || !a_vtable || !b_state || !b_vtable || !out_fut) {
        tep_async_panic("invalid join2 future");
    }
    TepAsyncJoin2State *s = (TepAsyncJoin2State *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("join2 allocation failed");
    s->a.state = a_state;
    s->a.vtable = a_vtable;
    s->b.state = b_state;
    s->b.vtable = b_vtable;
    s->a_size = a_size;
    s->b_size = b_size;
    s->a_offset = a_offset;
    s->b_offset = b_offset;
    s->a_has_val = a_has_val;
    s->b_has_val = b_has_val;
    s->a_drop_fn = a_drop_fn;
    s->b_drop_fn = b_drop_fn;
    if (a_has_val && a_size > 0) {
        s->a_buf = (unsigned char *)tep_async_alloc_aligned(a_size, a_align);
    }
    if (b_has_val && b_size > 0) {
        s->b_buf = (unsigned char *)tep_async_alloc_aligned(b_size, b_align);
    }
    out_fut->state = s;
    out_fut->vtable = tep_async_join2_vtable;
}

typedef struct TepAsyncJoinAllVec {
    unsigned char *data;
    size_t len;
    size_t cap;
} TepAsyncJoinAllVec;

typedef struct TepAsyncJoinAllState {
    TepAsyncFuture *futs;
    uint8_t *done;
    unsigned char *results;
    size_t count;
    size_t remaining;
    size_t elem_size;
    size_t elem_stride;
    TepDropFn elem_drop_fn;
    uint8_t has_val;
    int moved_out;
} TepAsyncJoinAllState;

static void tep_async_join_all_drop(void *raw) {
    TepAsyncJoinAllState *s = (TepAsyncJoinAllState *)raw;
    for (size_t i = 0; i < s->count; i++) {
        tep_async_future_drop(&s->futs[i]);
    }
    if (!s->moved_out && s->results && s->elem_drop_fn) {
        for (size_t i = 0; i < s->count; i++) {
            if (s->done[i]) s->elem_drop_fn(s->results + i * s->elem_stride);
        }
    }
    free(s->futs);
    free(s->done);
    free(s->results);
    free(s);
}

static uint8_t tep_async_join_all_poll(void *raw, void *cx, void *out) {
    TepAsyncJoinAllState *s = (TepAsyncJoinAllState *)raw;
    for (size_t i = 0; i < s->count; i++) {
        if (s->done[i]) continue;
        void *slot = (s->has_val && s->results && s->elem_size > 0)
                         ? (s->results + i * s->elem_stride)
                         : NULL;
        if (tep_async_future_poll(&s->futs[i], cx, slot)) {
            s->done[i] = 1;
            s->remaining--;
            tep_async_future_drop(&s->futs[i]);
        }
    }
    if (s->remaining > 0) return 0;
    if (out) {
        TepAsyncJoinAllVec *v = (TepAsyncJoinAllVec *)out;
        v->data = s->results;
        v->len = s->count;
        v->cap = s->count;
        s->results = NULL;
        s->moved_out = 1;
    }
    return 1;
}

static const void *const tep_async_join_all_vtable[2] = {
    (const void *)tep_async_join_all_drop,
    (const void *)tep_async_join_all_poll,
};

void tep_rt_async_join_all_new(const TepAsyncFuture *pairs, size_t count, size_t elem_size,
                               size_t elem_align, size_t elem_stride, TepDropFn elem_drop_fn,
                               uint8_t has_val, TepAsyncFuture *out_fut) {
    if (!out_fut) tep_async_panic("invalid join_all output");
    TepAsyncJoinAllState *s = (TepAsyncJoinAllState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("join_all allocation failed");
    s->count = count;
    s->remaining = count;
    s->elem_size = elem_size;
    s->elem_stride = elem_stride;
    s->elem_drop_fn = elem_drop_fn;
    s->has_val = has_val;
    if (count > 0) {
        if (!pairs) tep_async_panic("invalid join_all input");
        s->futs = (TepAsyncFuture *)calloc(count, sizeof(*s->futs));
        s->done = (uint8_t *)calloc(count, sizeof(*s->done));
        if (!s->futs || !s->done) tep_async_panic("join_all allocation failed");
        memcpy(s->futs, pairs, count * sizeof(*s->futs));
        if (elem_stride > 0) {
            if (count > SIZE_MAX / elem_stride) tep_async_panic("join_all size overflow");
            s->results = (unsigned char *)tep_async_alloc_aligned(count * elem_stride, elem_align);
        } else {
            s->results = (unsigned char *)tep_async_alloc_aligned(1, elem_align);
        }
    } else {
        s->results = (unsigned char *)tep_async_alloc_aligned(1, elem_align);
    }
    out_fut->state = s;
    out_fut->vtable = tep_async_join_all_vtable;
}

typedef struct TepAsyncSelect2State {
    TepAsyncFuture a;
    TepAsyncFuture b;
    size_t first_offset;
    size_t second_offset;
    uint8_t a_has_val;
    uint8_t b_has_val;
    uint8_t poll_b_first;
} TepAsyncSelect2State;

static _Atomic uint64_t tep_async_select_bias = 0;

static void tep_async_select2_drop(void *raw) {
    TepAsyncSelect2State *s = (TepAsyncSelect2State *)raw;
    tep_async_future_drop(&s->a);
    tep_async_future_drop(&s->b);
    free(s);
}

static uint8_t tep_async_select2_poll(void *raw, void *cx, void *out) {
    TepAsyncSelect2State *s = (TepAsyncSelect2State *)raw;
    unsigned char *dst = (unsigned char *)out;
    for (int step = 0; step < 2; step++) {
        int is_b = (step ^ (int)s->poll_b_first) & 1;
        if (!is_b) {
            void *slot = (dst && s->a_has_val) ? (dst + s->first_offset) : NULL;
            if (tep_async_future_poll(&s->a, cx, slot)) {
                tep_async_future_drop(&s->a);
                tep_async_future_drop(&s->b); // deterministically drop loser
                if (dst) dst[0] = 0;          // Either.First
                return 1;
            }
        } else {
            void *slot = (dst && s->b_has_val) ? (dst + s->second_offset) : NULL;
            if (tep_async_future_poll(&s->b, cx, slot)) {
                tep_async_future_drop(&s->b);
                tep_async_future_drop(&s->a); // deterministically drop loser
                if (dst) dst[0] = 1;          // Either.Second
                return 1;
            }
        }
    }
    return 0;
}

static const void *const tep_async_select2_vtable[2] = {
    (const void *)tep_async_select2_drop,
    (const void *)tep_async_select2_poll,
};

void tep_rt_async_select2_new(void *a_state, const void *const *a_vtable, void *b_state,
                              const void *const *b_vtable, size_t first_offset,
                              size_t second_offset, uint8_t a_has_val, uint8_t b_has_val,
                              TepAsyncFuture *out_fut) {
    if (!a_state || !a_vtable || !b_state || !b_vtable || !out_fut) {
        tep_async_panic("invalid select2 future");
    }
    TepAsyncSelect2State *s = (TepAsyncSelect2State *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("select2 allocation failed");
    s->a.state = a_state;
    s->a.vtable = a_vtable;
    s->b.state = b_state;
    s->b.vtable = b_vtable;
    s->first_offset = first_offset;
    s->second_offset = second_offset;
    s->a_has_val = a_has_val;
    s->b_has_val = b_has_val;
    s->poll_b_first = (uint8_t)(atomic_fetch_add_explicit(&tep_async_select_bias, 1,
                                                          memory_order_relaxed) &
                                1u);
    out_fut->state = s;
    out_fut->vtable = tep_async_select2_vtable;
}

// ---------------------------------------------------------------------------
// CancellationToken
// ---------------------------------------------------------------------------

typedef struct TepAsyncCancelToken TepAsyncCancelToken;
typedef struct TepAsyncCancelWaiter TepAsyncCancelWaiter;

struct TepAsyncCancelWaiter {
    TepAsyncWaker *waker;
    int in_list;
    TepAsyncCancelWaiter *prev;
    TepAsyncCancelWaiter *next;
};

// A leaf has neither lists nor a mutex. The first child or waiter
// publishes its registry, or cancellation installs the terminal sentinel.
// Neither pointer can change again while a strong reference exists.
typedef struct TepAsyncCancelList {
    pthread_mutex_t mu;
    _Atomic int cancelled;
    TepAsyncCancelToken *child_head;
    TepAsyncCancelToken *child_tail;
    TepAsyncCancelWaiter *wait_head;
    TepAsyncCancelWaiter *wait_tail;
} TepAsyncCancelList;

static TepAsyncCancelList tep_async_cancelled_leaf;

struct TepAsyncCancelToken {
    _Atomic size_t refs;
    _Atomic(TepAsyncCancelList *) list;
    TepAsyncCancelToken *parent; // retained strong ref
    // Weak links under the parent's registry mutex. Final release takes
    // that mutex before freeing, unless cancellation already detached us.
    TepAsyncCancelToken *prev;
    TepAsyncCancelToken *next;
};

static TepAsyncCancelList *tep_async_cancel_registry(TepAsyncCancelToken *tok) {
    TepAsyncCancelList *list = atomic_load_explicit(&tok->list, memory_order_acquire);
    if (list) return list;
    TepAsyncCancelList *fresh = (TepAsyncCancelList *)calloc(1, sizeof(*fresh));
    if (!fresh) tep_async_panic("cancellation registry allocation failed");
    atomic_init(&fresh->cancelled, 0);
    if (pthread_mutex_init(&fresh->mu, NULL) != 0) {
        tep_async_panic("cancellation token mutex init failed");
    }
    if (atomic_compare_exchange_strong_explicit(&tok->list, &list, fresh,
                                                memory_order_acq_rel, memory_order_acquire)) {
        return fresh;
    }
    pthread_mutex_destroy(&fresh->mu);
    free(fresh);
    return list;
}

static TepAsyncCancelToken *tep_async_cancel_retain(TepAsyncCancelToken *tok) {
    if (tok) (void)atomic_fetch_add_explicit(&tok->refs, 1, memory_order_relaxed);
    return tok;
}

static int tep_async_cancel_try_retain(TepAsyncCancelToken *tok) {
    size_t r = atomic_load_explicit(&tok->refs, memory_order_acquire);
    while (r > 0) {
        if (atomic_compare_exchange_weak_explicit(&tok->refs, &r, r + 1,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
            return 1;
        }
    }
    return 0;
}

static void tep_async_cancel_release(TepAsyncCancelToken *tok) {
    // A deep chain can lose its final references in one call.
    while (tok && atomic_fetch_sub_explicit(&tok->refs, 1, memory_order_acq_rel) == 1) {
        TepAsyncCancelToken *parent = tok->parent;
        if (parent) {
            TepAsyncCancelList *p = atomic_load_explicit(&parent->list, memory_order_acquire);
            pthread_mutex_lock(&p->mu);
            if (tok->prev) tok->prev->next = tok->next;
            else if (p->child_head == tok) p->child_head = tok->next;
            if (tok->next) tok->next->prev = tok->prev;
            else if (p->child_tail == tok) p->child_tail = tok->prev;
            pthread_mutex_unlock(&p->mu);
        }
        TepAsyncCancelList *list = atomic_load_explicit(&tok->list, memory_order_relaxed);
        if (list && list != &tep_async_cancelled_leaf) {
            pthread_mutex_destroy(&list->mu);
            free(list);
        }
        free(tok);
        tok = parent;
    }
}

void *tep_rt_async_cancel_token_new(void) {
    TepAsyncCancelToken *tok = (TepAsyncCancelToken *)calloc(1, sizeof(*tok));
    if (!tok) tep_async_panic("cancellation token allocation failed");
    atomic_init(&tok->refs, 1);
    atomic_init(&tok->list, NULL);
    return tok;
}

void *tep_rt_async_cancel_token_child(void *parent_ptr) {
    TepAsyncCancelToken *child = (TepAsyncCancelToken *)tep_rt_async_cancel_token_new();
    if (!parent_ptr) return child;
    TepAsyncCancelToken *parent = (TepAsyncCancelToken *)parent_ptr;

    TepAsyncCancelList *list = tep_async_cancel_registry(parent);
    if (list == &tep_async_cancelled_leaf) {
        atomic_store_explicit(&child->list, &tep_async_cancelled_leaf, memory_order_release);
        return child;
    }
    pthread_mutex_lock(&list->mu);
    if (atomic_load_explicit(&list->cancelled, memory_order_acquire)) {
        pthread_mutex_unlock(&list->mu);
        atomic_store_explicit(&child->list, &tep_async_cancelled_leaf, memory_order_release);
        return child;
    }
    child->prev = list->child_tail;
    if (list->child_tail) {
        list->child_tail->next = child;
    } else {
        list->child_head = child;
    }
    list->child_tail = child;
    child->parent = tep_async_cancel_retain(parent);
    pthread_mutex_unlock(&list->mu);
    return child;
}

void tep_rt_async_cancel_token_cancel(void *tok_ptr) {
    if (!tok_ptr) return;
    // Only the unique canceller of a parent can detach its children.
    // A retained, detached child's sibling link doubles as the work stack.
    // The original root may itself still be linked, so keep it separate.
    TepAsyncCancelToken *tok = tep_async_cancel_retain((TepAsyncCancelToken *)tok_ptr);
    TepAsyncCancelToken *stack = NULL;
    for (;;) {
        TepAsyncWaker *local_w[32];
        TepAsyncWaker **wakers = local_w;
        size_t wlen = 0, wcap = 32;

        TepAsyncCancelList *list = NULL;
        if (atomic_compare_exchange_strong_explicit(&tok->list, &list,
                                                    &tep_async_cancelled_leaf,
                                                    memory_order_acq_rel, memory_order_acquire)
            || list == &tep_async_cancelled_leaf) {
            goto release;
        }
        pthread_mutex_lock(&list->mu);
        if (atomic_exchange_explicit(&list->cancelled, 1, memory_order_acq_rel) == 0) {
            TepAsyncCancelWaiter *w = list->wait_head;
            list->wait_head = NULL;
            list->wait_tail = NULL;
            while (w) {
                TepAsyncCancelWaiter *next = w->next;
                w->prev = NULL;
                w->next = NULL;
                w->in_list = 0;
                if (w->waker) {
                    if (wlen == wcap) {
                        size_t ncap = wcap * 2;
                        TepAsyncWaker **nw = (wakers == local_w)
                                                 ? (TepAsyncWaker **)malloc(ncap * sizeof(*nw))
                                                 : (TepAsyncWaker **)realloc(wakers,
                                                                             ncap * sizeof(*nw));
                        if (!nw) tep_async_panic("cancellation waiter list OOM");
                        if (wakers == local_w) memcpy(nw, local_w, wlen * sizeof(*nw));
                        wakers = nw;
                        wcap = ncap;
                    }
                    wakers[wlen++] = w->waker;
                    w->waker = NULL;
                }
                w = next;
            }
            TepAsyncCancelToken *cn = list->child_head;
            list->child_head = NULL;
            list->child_tail = NULL;
            size_t detached = 0;
            while (cn) {
                TepAsyncCancelToken *next = cn->next;
                cn->prev = NULL;
                cn->next = NULL;
                if (tep_async_cancel_try_retain(cn)) {
                    // Only final release reads parent. Our temporary child
                    // reference excludes it until the detached link is clear.
                    cn->parent = NULL;
                    detached++;
                    cn->next = stack;
                    stack = cn;
                }
                cn = next;
            }
            // tok itself is retained until release, so this cannot free it.
            if (detached) atomic_fetch_sub_explicit(&tok->refs, detached, memory_order_acq_rel);
        }
        pthread_mutex_unlock(&list->mu);

        for (size_t i = 0; i < wlen; i++) {
            tep_rt_async_waker_wake(wakers[i]);
            tep_rt_async_waker_drop(wakers[i]);
        }
        if (wakers != local_w) free(wakers);
release:
        tep_async_cancel_release(tok);
        if (!stack) break;
        tok = stack;
        stack = tok->next;
        tok->next = NULL;
    }
}

int tep_rt_async_cancel_token_is_cancelled(void *tok_ptr) {
    if (!tok_ptr) return 0;
    TepAsyncCancelToken *tok = (TepAsyncCancelToken *)tok_ptr;
    TepAsyncCancelList *list = atomic_load_explicit(&tok->list, memory_order_acquire);
    return list == &tep_async_cancelled_leaf ||
           (list && atomic_load_explicit(&list->cancelled, memory_order_acquire));
}

void tep_rt_async_cancel_token_drop(void *tok_ptr) {
    tep_async_cancel_release((TepAsyncCancelToken *)tok_ptr);
}

typedef struct TepAsyncCancelledState {
    TepAsyncCancelToken *tok;
    TepAsyncCancelWaiter waiter;
} TepAsyncCancelledState;

static void tep_async_cancelled_drop(void *raw) {
    TepAsyncCancelledState *s = (TepAsyncCancelledState *)raw;
    if (s->tok) {
        TepAsyncCancelList *list = atomic_load_explicit(&s->tok->list, memory_order_acquire);
        if (list && list != &tep_async_cancelled_leaf) {
            TepAsyncWaker *old = NULL;
            pthread_mutex_lock(&list->mu);
            if (s->waiter.in_list) {
                if (s->waiter.prev) {
                    s->waiter.prev->next = s->waiter.next;
                } else {
                    list->wait_head = s->waiter.next;
                }
                if (s->waiter.next) {
                    s->waiter.next->prev = s->waiter.prev;
                } else {
                    list->wait_tail = s->waiter.prev;
                }
                s->waiter.in_list = 0;
                s->waiter.prev = NULL;
                s->waiter.next = NULL;
            }
            old = s->waiter.waker;
            s->waiter.waker = NULL;
            pthread_mutex_unlock(&list->mu);
            tep_rt_async_waker_drop(old);
        }
        tep_async_cancel_release(s->tok);
        s->tok = NULL;
    }
    free(s);
}

static uint8_t tep_async_cancelled_poll(void *raw, void *cx, void *out) {
    (void)out;
    TepAsyncCancelledState *s = (TepAsyncCancelledState *)raw;
    TepAsyncCancelList *list = tep_async_cancel_registry(s->tok);
    if (list == &tep_async_cancelled_leaf) return 1;
    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    TepAsyncWaker *old = NULL;
    pthread_mutex_lock(&list->mu);
    if (atomic_load_explicit(&list->cancelled, memory_order_acquire)) {
        pthread_mutex_unlock(&list->mu);
        tep_rt_async_waker_drop(wk);
        return 1;
    }
    old = s->waiter.waker;
    s->waiter.waker = wk;
    if (!s->waiter.in_list) {
        s->waiter.prev = list->wait_tail;
        s->waiter.next = NULL;
        s->waiter.in_list = 1;
        if (list->wait_tail) {
            list->wait_tail->next = &s->waiter;
        } else {
            list->wait_head = &s->waiter;
        }
        list->wait_tail = &s->waiter;
    }
    pthread_mutex_unlock(&list->mu);
    tep_rt_async_waker_drop(old);
    return 0;
}

static const void *const tep_async_cancelled_vtable[2] = {
    (const void *)tep_async_cancelled_drop,
    (const void *)tep_async_cancelled_poll,
};

void tep_rt_async_cancel_token_cancelled_new(void *tok_ptr, TepAsyncFuture *out_fut) {
    if (!tok_ptr || !out_fut) tep_async_panic("invalid cancel token");
    TepAsyncCancelledState *s = (TepAsyncCancelledState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("cancelled future allocation failed");
    s->tok = tep_async_cancel_retain((TepAsyncCancelToken *)tok_ptr);
    out_fut->state = s;
    out_fut->vtable = tep_async_cancelled_vtable;
}

// ---------------------------------------------------------------------------
// AsyncMutex[T] (fair FIFO wakeup, guard safe to hold across await)
// ---------------------------------------------------------------------------

typedef struct TepAsyncMutexWaiter {
    TepAsyncWaker *waker;
    int in_queue;
    int acquired;
    struct TepAsyncMutexWaiter *prev;
    struct TepAsyncMutexWaiter *next;
} TepAsyncMutexWaiter;

typedef struct TepAsyncMutex {
    _Atomic size_t refs;
    pthread_mutex_t mu;
    int locked;
    int value_alive;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
    TepAsyncMutexWaiter *wait_head;
    TepAsyncMutexWaiter *wait_tail;
} TepAsyncMutex;

static void *tep_async_mutex_data(TepAsyncMutex *m) {
    return (unsigned char *)m + m->data_offset;
}

void *tep_rt_async_mutex_new(const void *init, size_t size, size_t align, TepDropFn drop_fn) {
    size_t eff_align = tep_async_norm_align(align);
    if (eff_align < _Alignof(TepAsyncMutex)) eff_align = _Alignof(TepAsyncMutex);
    size_t offset = tep_async_align_up(sizeof(TepAsyncMutex), eff_align);
    size_t alloc_data = size ? size : 1;
    if (alloc_data > SIZE_MAX - offset) tep_async_panic("async mutex size overflow");
    TepAsyncMutex *m = (TepAsyncMutex *)tep_async_alloc_aligned(offset + alloc_data, eff_align);
    if (pthread_mutex_init(&m->mu, NULL) != 0) tep_async_panic("async mutex init failed");
    m->data_offset = offset;
    m->data_size = size;
    m->drop_fn = drop_fn;
    atomic_init(&m->refs, 1);
    m->value_alive = 1;
    if (size > 0 && init) memcpy(tep_async_mutex_data(m), init, size);
    return m;
}

int tep_rt_async_mutex_try_lock(void *m_ptr, void **data_out) {
    TepAsyncMutex *m = (TepAsyncMutex *)m_ptr;
    pthread_mutex_lock(&m->mu);
    if (!m->locked && !m->wait_head) {
        tep_sync_retain(&m->refs);
        m->locked = 1;
        pthread_mutex_unlock(&m->mu);
        if (data_out) *data_out = tep_async_mutex_data(m);
        return 1;
    }
    pthread_mutex_unlock(&m->mu);
    return 0;
}

void tep_rt_async_mutex_drop(void *m_ptr);

void tep_rt_async_mutex_unlock(void *m_ptr) {
    if (!m_ptr) return;
    TepAsyncMutex *m = (TepAsyncMutex *)m_ptr;
    TepAsyncWaker *wk = NULL;
    pthread_mutex_lock(&m->mu);
    if (m->wait_head) {
        TepAsyncMutexWaiter *w = m->wait_head;
        m->wait_head = w->next;
        if (m->wait_head) {
            m->wait_head->prev = NULL;
        } else {
            m->wait_tail = NULL;
        }
        w->prev = NULL;
        w->next = NULL;
        w->in_queue = 0;
        w->acquired = 1;
        wk = w->waker;
        w->waker = NULL;
        // Ownership transfers directly to `w`; keep m->locked == 1.
    } else {
        m->locked = 0;
    }
    pthread_mutex_unlock(&m->mu);
    if (wk) {
        tep_rt_async_waker_wake(wk);
        tep_rt_async_waker_drop(wk);
    }
    tep_rt_async_mutex_drop(m);
}

void tep_rt_async_mutex_into_inner(void *m_ptr, void *out) {
    if (!m_ptr) return;
    TepAsyncMutex *m = (TepAsyncMutex *)m_ptr;
    if (atomic_load_explicit(&m->refs, memory_order_acquire) != 1)
        tep_async_panic("into_inner with outstanding async mutex users");
    if (m->value_alive) {
        if (m->data_size > 0 && out) {
            memcpy(out, tep_async_mutex_data(m), m->data_size);
        }
        m->value_alive = 0;
    }
    pthread_mutex_destroy(&m->mu);
    free(m);
}

void tep_rt_async_mutex_drop(void *m_ptr) {
    if (!m_ptr) return;
    TepAsyncMutex *m = (TepAsyncMutex *)m_ptr;
    if (!tep_sync_last(&m->refs)) return;
    if (m->value_alive && m->drop_fn) {
        m->drop_fn(tep_async_mutex_data(m));
    }
    pthread_mutex_destroy(&m->mu);
    free(m);
}

typedef struct TepAsyncMutexLockState {
    TepAsyncMutex *mutex;
    TepAsyncMutexWaiter waiter;
    int handed_off;
} TepAsyncMutexLockState;

static void tep_async_mutex_lock_drop(void *raw) {
    TepAsyncMutexLockState *s = (TepAsyncMutexLockState *)raw;
    if (s->mutex) {
        TepAsyncWaker *old = NULL;
        int need_unlock = 0;
        pthread_mutex_lock(&s->mutex->mu);
        if (s->waiter.in_queue) {
            if (s->waiter.prev) {
                s->waiter.prev->next = s->waiter.next;
            } else {
                s->mutex->wait_head = s->waiter.next;
            }
            if (s->waiter.next) {
                s->waiter.next->prev = s->waiter.prev;
            } else {
                s->mutex->wait_tail = s->waiter.prev;
            }
            s->waiter.in_queue = 0;
            s->waiter.prev = NULL;
            s->waiter.next = NULL;
        } else if (s->waiter.acquired && !s->handed_off) {
            need_unlock = 1;
        }
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&s->mutex->mu);
        tep_rt_async_waker_drop(old);
        if (need_unlock) tep_rt_async_mutex_unlock(s->mutex);
        else if (!s->handed_off) tep_rt_async_mutex_drop(s->mutex);
        s->mutex = NULL;
    }
    free(s);
}

static uint8_t tep_async_mutex_lock_poll(void *raw, void *cx, void *out) {
    TepAsyncMutexLockState *s = (TepAsyncMutexLockState *)raw;
    TepAsyncMutex *m = s->mutex;
    if (!m) tep_async_panic("polled completed mutex lock");

    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    TepAsyncWaker *old = NULL;
    pthread_mutex_lock(&m->mu);
    if (s->waiter.acquired) {
        s->handed_off = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&m->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (out) {
            void *pair[2] = {m, tep_async_mutex_data(m)};
            memcpy(out, pair, sizeof(pair));
        }
        return 1;
    }
    if (!m->locked && !m->wait_head) {
        m->locked = 1;
        s->waiter.acquired = 1;
        s->handed_off = 1;
        pthread_mutex_unlock(&m->mu);
        tep_rt_async_waker_drop(wk);
        if (out) {
            void *pair[2] = {m, tep_async_mutex_data(m)};
            memcpy(out, pair, sizeof(pair));
        }
        return 1;
    }
    old = s->waiter.waker;
    s->waiter.waker = wk;
    if (!s->waiter.in_queue) {
        s->waiter.prev = m->wait_tail;
        s->waiter.next = NULL;
        s->waiter.in_queue = 1;
        if (m->wait_tail) {
            m->wait_tail->next = &s->waiter;
        } else {
            m->wait_head = &s->waiter;
        }
        m->wait_tail = &s->waiter;
    }
    pthread_mutex_unlock(&m->mu);
    tep_rt_async_waker_drop(old);
    return 0;
}

static const void *const tep_async_mutex_lock_vtable[2] = {
    (const void *)tep_async_mutex_lock_drop,
    (const void *)tep_async_mutex_lock_poll,
};

void tep_rt_async_mutex_lock_new(void *m_ptr, TepAsyncFuture *out_fut) {
    if (!m_ptr || !out_fut) tep_async_panic("invalid async mutex");
    TepAsyncMutexLockState *s = (TepAsyncMutexLockState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async mutex lock allocation failed");
    // A pending future owns one reference, transferred to its guard on Ready.
    s->mutex = (TepAsyncMutex *)m_ptr;
    tep_sync_retain(&s->mutex->refs);
    out_fut->state = s;
    out_fut->vtable = tep_async_mutex_lock_vtable;
}

// ---------------------------------------------------------------------------
// AsyncChannel (rendezvous, bounded, unbounded MPMC)
// ---------------------------------------------------------------------------

enum {
    TEP_ASYNC_CHAN_RENDEZVOUS = 0,
    TEP_ASYNC_CHAN_BOUNDED = 1,
    TEP_ASYNC_CHAN_UNBOUNDED = 2,
};

enum {
    TEP_ASYNC_CHAN_OK = 0,
    TEP_ASYNC_CHAN_WOULD_BLOCK = 1,
    TEP_ASYNC_CHAN_DISCONNECTED = 2,
};

typedef struct TepAsyncChanWaiter {
    TepAsyncWaker *waker;
    unsigned char *item_buf;
    int status; // 0 = waiting, 1 = matched/ok, 2 = disconnected
    int in_queue;
    struct TepAsyncChanWaiter *prev;
    struct TepAsyncChanWaiter *next;
} TepAsyncChanWaiter;

typedef struct TepAsyncChannel {
    _Atomic size_t refs;
    pthread_mutex_t mu;
    int kind;
    size_t senders;
    size_t receivers;

    size_t elem_size;
    size_t elem_align;
    size_t elem_stride;
    TepDropFn drop_fn;

    unsigned char *buf;
    size_t cap;
    size_t head;
    size_t tail;
    size_t len;

    TepAsyncChanWaiter *send_head;
    TepAsyncChanWaiter *send_tail;
    TepAsyncChanWaiter *recv_head;
    TepAsyncChanWaiter *recv_tail;
} TepAsyncChannel;

static TepAsyncChannel *tep_async_chan_retain(TepAsyncChannel *ch) {
    if (ch) (void)atomic_fetch_add_explicit(&ch->refs, 1, memory_order_relaxed);
    return ch;
}

static void tep_async_chan_release(TepAsyncChannel *ch) {
    if (!ch) return;
    if (atomic_fetch_sub_explicit(&ch->refs, 1, memory_order_acq_rel) != 1) return;
    if (ch->drop_fn && ch->buf && ch->elem_stride > 0) {
        for (size_t i = 0; i < ch->len; i++) {
            size_t idx = (ch->head + i) % ch->cap;
            ch->drop_fn(ch->buf + idx * ch->elem_stride);
        }
    }
    free(ch->buf);
    pthread_mutex_destroy(&ch->mu);
    free(ch);
}

static void tep_async_chan_wait_push(TepAsyncChanWaiter **head, TepAsyncChanWaiter **tail,
                                     TepAsyncChanWaiter *w) {
    w->prev = *tail;
    w->next = NULL;
    w->in_queue = 1;
    if (*tail) {
        (*tail)->next = w;
    } else {
        *head = w;
    }
    *tail = w;
}

static void tep_async_chan_wait_unlink(TepAsyncChanWaiter **head, TepAsyncChanWaiter **tail,
                                       TepAsyncChanWaiter *w) {
    if (!w->in_queue) return;
    if (w->prev) {
        w->prev->next = w->next;
    } else {
        *head = w->next;
    }
    if (w->next) {
        w->next->prev = w->prev;
    } else {
        *tail = w->prev;
    }
    w->prev = NULL;
    w->next = NULL;
    w->in_queue = 0;
}

static TepAsyncChanWaiter *tep_async_chan_wait_pop(TepAsyncChanWaiter **head,
                                                   TepAsyncChanWaiter **tail) {
    TepAsyncChanWaiter *w = *head;
    if (!w) return NULL;
    tep_async_chan_wait_unlink(head, tail, w);
    return w;
}

static void tep_async_chan_grow_locked(TepAsyncChannel *ch) {
    size_t new_cap = ch->cap ? ch->cap * 2 : 16;
    if (ch->elem_stride > 0 && new_cap > SIZE_MAX / ch->elem_stride) {
        tep_async_panic("async channel buffer overflow");
    }
    size_t bytes = ch->elem_stride ? new_cap * ch->elem_stride : 1;
    unsigned char *next = (unsigned char *)tep_async_alloc_aligned(bytes, ch->elem_align);
    if (ch->elem_size > 0 && ch->len > 0) {
        for (size_t i = 0; i < ch->len; i++) {
            size_t src_idx = (ch->head + i) % ch->cap;
            memcpy(next + i * ch->elem_stride, ch->buf + src_idx * ch->elem_stride, ch->elem_size);
        }
    }
    free(ch->buf);
    ch->buf = next;
    ch->cap = new_cap;
    ch->head = 0;
    ch->tail = ch->len;
}

static void tep_async_chan_push_buf_locked(TepAsyncChannel *ch, const void *item) {
    if (ch->kind == TEP_ASYNC_CHAN_UNBOUNDED && ch->len == ch->cap) {
        tep_async_chan_grow_locked(ch);
    }
    if (ch->elem_size > 0 && item) {
        memcpy(ch->buf + ch->tail * ch->elem_stride, item, ch->elem_size);
    }
    ch->tail = (ch->tail + 1) % ch->cap;
    ch->len++;
}

static void tep_async_chan_pop_buf_locked(TepAsyncChannel *ch, void *out) {
    if (ch->elem_size > 0 && out) {
        memcpy(out, ch->buf + ch->head * ch->elem_stride, ch->elem_size);
    }
    ch->head = (ch->head + 1) % ch->cap;
    ch->len--;
}

static TepAsyncChannel *tep_async_chan_create(int kind, size_t cap, size_t elem_size,
                                              size_t elem_align, size_t elem_stride,
                                              TepDropFn drop_fn) {
    TepAsyncChannel *ch = (TepAsyncChannel *)calloc(1, sizeof(*ch));
    if (!ch) tep_async_panic("async channel allocation failed");
    // Initial 2 refs: one for AsyncSender, one for AsyncReceiver.
    atomic_init(&ch->refs, 2);
    if (pthread_mutex_init(&ch->mu, NULL) != 0) tep_async_panic("async channel mutex init failed");
    ch->kind = kind;
    ch->senders = 1;
    ch->receivers = 1;
    ch->elem_size = elem_size;
    ch->elem_align = tep_async_norm_align(elem_align);
    ch->elem_stride = elem_stride;
    ch->drop_fn = drop_fn;
    if (kind == TEP_ASYNC_CHAN_BOUNDED) {
        if (elem_stride > 0 && cap > SIZE_MAX / elem_stride) {
            tep_async_panic("async channel size overflow");
        }
        ch->cap = cap;
        size_t bytes = elem_stride ? cap * elem_stride : 1;
        ch->buf = (unsigned char *)tep_async_alloc_aligned(bytes, ch->elem_align);
    }
    return ch;
}

void *tep_rt_async_chan_bounded(size_t cap, size_t elem_size, size_t elem_align,
                                size_t elem_stride, TepDropFn drop_fn) {
    int kind = (cap == 0) ? TEP_ASYNC_CHAN_RENDEZVOUS : TEP_ASYNC_CHAN_BOUNDED;
    return tep_async_chan_create(kind, cap, elem_size, elem_align, elem_stride, drop_fn);
}

void *tep_rt_async_chan_unbounded(size_t elem_size, size_t elem_align, size_t elem_stride,
                                  TepDropFn drop_fn) {
    return tep_async_chan_create(TEP_ASYNC_CHAN_UNBOUNDED, 0, elem_size, elem_align, elem_stride,
                                 drop_fn);
}

void tep_rt_async_chan_sender_clone(void *ch_ptr) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    ch->senders++;
    pthread_mutex_unlock(&ch->mu);
    (void)tep_async_chan_retain(ch);
}

void tep_rt_async_chan_receiver_clone(void *ch_ptr) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    ch->receivers++;
    pthread_mutex_unlock(&ch->mu);
    (void)tep_async_chan_retain(ch);
}

static void tep_async_chan_wake_all_disconnected(TepAsyncChanWaiter **head,
                                                 TepAsyncChanWaiter **tail,
                                                 TepAsyncChannel *ch) {
    TepAsyncWaker *local_w[32];
    TepAsyncWaker **wakers = local_w;
    size_t len = 0, cap = 32;
    while (*head) {
        TepAsyncChanWaiter *w = tep_async_chan_wait_pop(head, tail);
        w->status = 2;
        if (w->waker) {
            if (len == cap) {
                size_t ncap = cap * 2;
                TepAsyncWaker **nw = (wakers == local_w)
                                         ? (TepAsyncWaker **)malloc(ncap * sizeof(*nw))
                                         : (TepAsyncWaker **)realloc(wakers, ncap * sizeof(*nw));
                if (!nw) tep_async_panic("async channel wake OOM");
                if (wakers == local_w) memcpy(nw, local_w, len * sizeof(*nw));
                wakers = nw;
                cap = ncap;
            }
            wakers[len++] = w->waker;
            w->waker = NULL;
        }
    }
    pthread_mutex_unlock(&ch->mu);
    for (size_t i = 0; i < len; i++) {
        tep_rt_async_waker_wake(wakers[i]);
        tep_rt_async_waker_drop(wakers[i]);
    }
    if (wakers != local_w) free(wakers);
}

void tep_rt_async_chan_sender_drop(void *ch_ptr) {
    if (!ch_ptr) return;
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    if (ch->senders > 0) ch->senders--;
    if (ch->senders == 0) {
        tep_async_chan_wake_all_disconnected(&ch->recv_head, &ch->recv_tail, ch);
    } else {
        pthread_mutex_unlock(&ch->mu);
    }
    tep_async_chan_release(ch);
}

void tep_rt_async_chan_receiver_drop(void *ch_ptr) {
    if (!ch_ptr) return;
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    if (ch->receivers > 0) ch->receivers--;
    if (ch->receivers == 0) {
        tep_async_chan_wake_all_disconnected(&ch->send_head, &ch->send_tail, ch);
    } else {
        pthread_mutex_unlock(&ch->mu);
    }
    tep_async_chan_release(ch);
}

int tep_rt_async_chan_try_send(void *ch_ptr, const void *item) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    TepAsyncWaker *wake_rx = NULL;
    pthread_mutex_lock(&ch->mu);
    if (ch->receivers == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_ASYNC_CHAN_DISCONNECTED;
    }
    if (ch->recv_head) {
        TepAsyncChanWaiter *rw = tep_async_chan_wait_pop(&ch->recv_head, &ch->recv_tail);
        if (ch->elem_size > 0 && item && rw->item_buf) {
            memcpy(rw->item_buf, item, ch->elem_size);
        }
        rw->status = 1;
        wake_rx = rw->waker;
        rw->waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_wake(wake_rx);
        tep_rt_async_waker_drop(wake_rx);
        return TEP_ASYNC_CHAN_OK;
    }
    if ((ch->kind == TEP_ASYNC_CHAN_BOUNDED && ch->len < ch->cap) ||
        ch->kind == TEP_ASYNC_CHAN_UNBOUNDED) {
        tep_async_chan_push_buf_locked(ch, item);
        pthread_mutex_unlock(&ch->mu);
        return TEP_ASYNC_CHAN_OK;
    }
    pthread_mutex_unlock(&ch->mu);
    return TEP_ASYNC_CHAN_WOULD_BLOCK;
}

int tep_rt_async_chan_try_recv(void *ch_ptr, void *out) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    TepAsyncWaker *wake_tx = NULL;
    pthread_mutex_lock(&ch->mu);
    if (ch->len > 0) {
        tep_async_chan_pop_buf_locked(ch, out);
        if (ch->send_head) {
            TepAsyncChanWaiter *sw = tep_async_chan_wait_pop(&ch->send_head, &ch->send_tail);
            tep_async_chan_push_buf_locked(ch, sw->item_buf);
            sw->status = 1;
            wake_tx = sw->waker;
            sw->waker = NULL;
        }
        pthread_mutex_unlock(&ch->mu);
        if (wake_tx) {
            tep_rt_async_waker_wake(wake_tx);
            tep_rt_async_waker_drop(wake_tx);
        }
        return TEP_ASYNC_CHAN_OK;
    }
    if (ch->kind == TEP_ASYNC_CHAN_RENDEZVOUS && ch->send_head) {
        TepAsyncChanWaiter *sw = tep_async_chan_wait_pop(&ch->send_head, &ch->send_tail);
        if (ch->elem_size > 0 && out && sw->item_buf) {
            memcpy(out, sw->item_buf, ch->elem_size);
        }
        sw->status = 1;
        wake_tx = sw->waker;
        sw->waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_wake(wake_tx);
        tep_rt_async_waker_drop(wake_tx);
        return TEP_ASYNC_CHAN_OK;
    }
    if (ch->senders == 0) {
        pthread_mutex_unlock(&ch->mu);
        return TEP_ASYNC_CHAN_DISCONNECTED;
    }
    pthread_mutex_unlock(&ch->mu);
    return TEP_ASYNC_CHAN_WOULD_BLOCK;
}

size_t tep_rt_async_chan_len(void *ch_ptr) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    size_t len = ch->len;
    pthread_mutex_unlock(&ch->mu);
    return len;
}

int tep_rt_async_chan_is_closed(void *ch_ptr) {
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    pthread_mutex_lock(&ch->mu);
    int closed = (ch->senders == 0 || ch->receivers == 0);
    pthread_mutex_unlock(&ch->mu);
    return closed;
}

typedef struct TepAsyncChanSendState {
    TepAsyncChannel *ch;
    TepAsyncChanWaiter waiter;
    size_t err_tag_offset;
    size_t err_val_offset;
    int item_moved;
} TepAsyncChanSendState;

static void tep_async_chan_send_drop(void *raw) {
    TepAsyncChanSendState *s = (TepAsyncChanSendState *)raw;
    if (s->ch) {
        TepAsyncWaker *old = NULL;
        int already_sent = 0;
        pthread_mutex_lock(&s->ch->mu);
        if (s->waiter.in_queue) {
            tep_async_chan_wait_unlink(&s->ch->send_head, &s->ch->send_tail, &s->waiter);
        } else if (s->waiter.status == 1) {
            already_sent = 1;
        }
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&s->ch->mu);
        tep_rt_async_waker_drop(old);
        if (!s->item_moved && !already_sent && s->ch->drop_fn && s->waiter.item_buf) {
            s->ch->drop_fn(s->waiter.item_buf);
        }
        tep_async_chan_release(s->ch);
        s->ch = NULL;
    }
    free(s->waiter.item_buf);
    free(s);
}

static uint8_t tep_async_chan_send_poll(void *raw, void *cx, void *out) {
    TepAsyncChanSendState *s = (TepAsyncChanSendState *)raw;
    TepAsyncChannel *ch = s->ch;
    unsigned char *dst = (unsigned char *)out;
    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    TepAsyncWaker *wake_rx = NULL;
    TepAsyncWaker *old = NULL;

    pthread_mutex_lock(&ch->mu);
    if (s->waiter.status == 1) {
        s->item_moved = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (dst) dst[0] = 0; // Result.Ok(())
        return 1;
    }
    if (s->waiter.status == 2 || ch->receivers == 0) {
        if (s->waiter.in_queue) {
            tep_async_chan_wait_unlink(&ch->send_head, &ch->send_tail, &s->waiter);
        }
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (dst) {
            dst[0] = 1;                    // Result.Err
            dst[s->err_tag_offset] = 0;    // SendError.Disconnected
            if (ch->elem_size > 0 && s->waiter.item_buf) {
                memcpy(dst + s->err_val_offset, s->waiter.item_buf, ch->elem_size);
            }
            s->item_moved = 1;
        }
        return 1;
    }
    if (ch->recv_head) {
        TepAsyncChanWaiter *rw = tep_async_chan_wait_pop(&ch->recv_head, &ch->recv_tail);
        if (ch->elem_size > 0 && s->waiter.item_buf && rw->item_buf) {
            memcpy(rw->item_buf, s->waiter.item_buf, ch->elem_size);
        }
        rw->status = 1;
        wake_rx = rw->waker;
        rw->waker = NULL;
        s->waiter.status = 1;
        s->item_moved = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        tep_rt_async_waker_wake(wake_rx);
        tep_rt_async_waker_drop(wake_rx);
        if (dst) dst[0] = 0;
        return 1;
    }
    if ((ch->kind == TEP_ASYNC_CHAN_BOUNDED && ch->len < ch->cap) ||
        ch->kind == TEP_ASYNC_CHAN_UNBOUNDED) {
        tep_async_chan_push_buf_locked(ch, s->waiter.item_buf);
        s->waiter.status = 1;
        s->item_moved = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (dst) dst[0] = 0;
        return 1;
    }
    old = s->waiter.waker;
    s->waiter.waker = wk;
    if (!s->waiter.in_queue) {
        tep_async_chan_wait_push(&ch->send_head, &ch->send_tail, &s->waiter);
    }
    pthread_mutex_unlock(&ch->mu);
    tep_rt_async_waker_drop(old);
    return 0;
}

static const void *const tep_async_chan_send_vtable[2] = {
    (const void *)tep_async_chan_send_drop,
    (const void *)tep_async_chan_send_poll,
};

void tep_rt_async_chan_send_new(void *ch_ptr, const void *item, size_t err_tag_offset,
                                size_t err_val_offset, TepAsyncFuture *out_fut) {
    if (!ch_ptr || !out_fut) tep_async_panic("invalid async channel send");
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    TepAsyncChanSendState *s = (TepAsyncChanSendState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async channel send allocation failed");
    s->ch = tep_async_chan_retain(ch);
    s->err_tag_offset = err_tag_offset;
    s->err_val_offset = err_val_offset;
    s->waiter.item_buf = (unsigned char *)tep_async_alloc_aligned(
        ch->elem_size ? ch->elem_size : 1, ch->elem_align);
    if (ch->elem_size > 0 && item) memcpy(s->waiter.item_buf, item, ch->elem_size);
    out_fut->state = s;
    out_fut->vtable = tep_async_chan_send_vtable;
}

typedef struct TepAsyncChanRecvState {
    TepAsyncChannel *ch;
    TepAsyncChanWaiter waiter;
    size_t ok_offset;
    int item_moved;
} TepAsyncChanRecvState;

static void tep_async_chan_recv_drop(void *raw) {
    TepAsyncChanRecvState *s = (TepAsyncChanRecvState *)raw;
    if (s->ch) {
        TepAsyncWaker *old = NULL;
        int received = 0;
        pthread_mutex_lock(&s->ch->mu);
        if (s->waiter.in_queue) {
            tep_async_chan_wait_unlink(&s->ch->recv_head, &s->ch->recv_tail, &s->waiter);
        } else if (s->waiter.status == 1) {
            received = 1;
        }
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&s->ch->mu);
        tep_rt_async_waker_drop(old);
        if (received && !s->item_moved && s->ch->drop_fn && s->waiter.item_buf) {
            s->ch->drop_fn(s->waiter.item_buf);
        }
        tep_async_chan_release(s->ch);
        s->ch = NULL;
    }
    free(s->waiter.item_buf);
    free(s);
}

static uint8_t tep_async_chan_recv_poll(void *raw, void *cx, void *out) {
    TepAsyncChanRecvState *s = (TepAsyncChanRecvState *)raw;
    TepAsyncChannel *ch = s->ch;
    unsigned char *dst = (unsigned char *)out;
    TepAsyncWaker *wk = (TepAsyncWaker *)tep_rt_async_cx_waker(cx);
    TepAsyncWaker *wake_tx = NULL;
    TepAsyncWaker *old = NULL;

    pthread_mutex_lock(&ch->mu);
    if (s->waiter.status == 1) {
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (dst) {
            dst[0] = 0; // Result.Ok
            if (ch->elem_size > 0 && s->waiter.item_buf) {
                memcpy(dst + s->ok_offset, s->waiter.item_buf, ch->elem_size);
            }
            s->item_moved = 1;
        }
        return 1;
    }
    if (ch->len > 0) {
        tep_async_chan_pop_buf_locked(ch, s->waiter.item_buf);
        if (ch->send_head) {
            TepAsyncChanWaiter *sw = tep_async_chan_wait_pop(&ch->send_head, &ch->send_tail);
            tep_async_chan_push_buf_locked(ch, sw->item_buf);
            sw->status = 1;
            wake_tx = sw->waker;
            sw->waker = NULL;
        }
        s->waiter.status = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (wake_tx) {
            tep_rt_async_waker_wake(wake_tx);
            tep_rt_async_waker_drop(wake_tx);
        }
        if (dst) {
            dst[0] = 0;
            if (ch->elem_size > 0 && s->waiter.item_buf) {
                memcpy(dst + s->ok_offset, s->waiter.item_buf, ch->elem_size);
            }
            s->item_moved = 1;
        }
        return 1;
    }
    if (ch->kind == TEP_ASYNC_CHAN_RENDEZVOUS && ch->send_head) {
        TepAsyncChanWaiter *sw = tep_async_chan_wait_pop(&ch->send_head, &ch->send_tail);
        if (ch->elem_size > 0 && s->waiter.item_buf && sw->item_buf) {
            memcpy(s->waiter.item_buf, sw->item_buf, ch->elem_size);
        }
        sw->status = 1;
        wake_tx = sw->waker;
        sw->waker = NULL;
        s->waiter.status = 1;
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        tep_rt_async_waker_wake(wake_tx);
        tep_rt_async_waker_drop(wake_tx);
        if (dst) {
            dst[0] = 0;
            if (ch->elem_size > 0 && s->waiter.item_buf) {
                memcpy(dst + s->ok_offset, s->waiter.item_buf, ch->elem_size);
            }
            s->item_moved = 1;
        }
        return 1;
    }
    if (s->waiter.status == 2 || ch->senders == 0) {
        if (s->waiter.in_queue) {
            tep_async_chan_wait_unlink(&ch->recv_head, &ch->recv_tail, &s->waiter);
        }
        old = s->waiter.waker;
        s->waiter.waker = NULL;
        pthread_mutex_unlock(&ch->mu);
        tep_rt_async_waker_drop(old);
        tep_rt_async_waker_drop(wk);
        if (dst) dst[0] = 1; // Result.Err(RecvError.Disconnected)
        return 1;
    }
    old = s->waiter.waker;
    s->waiter.waker = wk;
    if (!s->waiter.in_queue) {
        tep_async_chan_wait_push(&ch->recv_head, &ch->recv_tail, &s->waiter);
    }
    pthread_mutex_unlock(&ch->mu);
    tep_rt_async_waker_drop(old);
    return 0;
}

static const void *const tep_async_chan_recv_vtable[2] = {
    (const void *)tep_async_chan_recv_drop,
    (const void *)tep_async_chan_recv_poll,
};

void tep_rt_async_chan_recv_new(void *ch_ptr, size_t ok_offset, TepAsyncFuture *out_fut) {
    if (!ch_ptr || !out_fut) tep_async_panic("invalid async channel recv");
    TepAsyncChannel *ch = (TepAsyncChannel *)ch_ptr;
    TepAsyncChanRecvState *s = (TepAsyncChanRecvState *)calloc(1, sizeof(*s));
    if (!s) tep_async_panic("async channel recv allocation failed");
    s->ch = tep_async_chan_retain(ch);
    s->ok_offset = ok_offset;
    s->waiter.item_buf = (unsigned char *)tep_async_alloc_aligned(
        ch->elem_size ? ch->elem_size : 1, ch->elem_align);
    out_fut->state = s;
    out_fut->vtable = tep_async_chan_recv_vtable;
}

#endif
