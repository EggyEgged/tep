// Thread-safe synchronization primitives and C11 atomics for tep.
// All POSIX primitives live inside heap-allocated structs behind opaque pointers
// so moving tep values never invalidates primitive addresses.
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <time.h>

typedef void (*TepDropFn)(void *);

static _Noreturn void tep_sync_panic(const char *site, const char *msg) {
    tep_rt_panic(site, msg, strlen(msg));
}

// Each live guard or permit keeps its own reference. The source handle
// may be dropped first. Only the last release destroys the native object.
static void tep_sync_retain(_Atomic size_t *refs) {
    if (atomic_fetch_add_explicit(refs, 1, memory_order_relaxed) >= PTRDIFF_MAX)
        tep_sync_panic("sync", "too many outstanding guards");
}

static int tep_sync_last(_Atomic size_t *refs) {
    return atomic_fetch_sub_explicit(refs, 1, memory_order_acq_rel) == 1;
}

static size_t tep_sync_norm_align(size_t align) {
    if (align == 0) align = 1;
    if ((align & (align - 1)) != 0)
        tep_sync_panic("sync", "alignment must be a power of two");
    if (align < sizeof(void *)) align = sizeof(void *);
    return align;
}

static size_t tep_sync_align_up(size_t val, size_t align) {
    size_t mask = align - 1;
    if (val > SIZE_MAX - mask)
        tep_sync_panic("sync", "allocation size overflow");
    return (val + mask) & ~mask;
}

static void *tep_sync_alloc_struct(size_t header_size, size_t header_align,
                                   size_t data_size, size_t data_align,
                                   size_t *out_offset) {
    size_t eff_align = tep_sync_norm_align(data_align);
    if (eff_align < header_align) eff_align = header_align;
    size_t data_offset = tep_sync_align_up(header_size, eff_align);
    // Reserve at least 1 byte for zero-sized values so data pointers stay in-bounds.
    size_t alloc_data = data_size ? data_size : 1;
    if (alloc_data > SIZE_MAX - data_offset)
        tep_sync_panic("sync", "allocation size overflow");
    size_t total = data_offset + alloc_data;
    void *ptr = NULL;
    int rc = posix_memalign(&ptr, eff_align, total);
    if (rc != 0 || !ptr)
        tep_sync_panic("sync", "allocation failed");
    *out_offset = data_offset;
    return ptr;
}

static void tep_sync_deadline(uint64_t ms, struct timespec *ts) {
    if (clock_gettime(CLOCK_MONOTONIC, ts) != 0)
        tep_sync_panic("sync", "clock_gettime failed");
    uint64_t add_sec = ms / 1000u;
    uint64_t add_nsec = (ms % 1000u) * 1000000u;
    if (ts->tv_sec < 0) {
        ts->tv_sec = 0;
        ts->tv_nsec = 0;
    }
    uint64_t nsec = (uint64_t)ts->tv_nsec + add_nsec;
    if (nsec >= 1000000000u) {
        nsec -= 1000000000u;
        add_sec += 1u;
    }
    uint64_t max_sec = sizeof(time_t) == 4 ? (uint64_t)INT32_MAX : (uint64_t)INT64_MAX;
    uint64_t cur_sec = (uint64_t)ts->tv_sec;
    if (cur_sec >= max_sec || add_sec > max_sec - cur_sec) {
        ts->tv_sec = (time_t)max_sec;
        ts->tv_nsec = 999999999L;
    } else {
        ts->tv_sec = (time_t)(cur_sec + add_sec);
        ts->tv_nsec = (long)nsec;
    }
}

static void tep_sync_cond_init_monotonic(pthread_cond_t *cv) {
    pthread_condattr_t attr;
    int rc = pthread_condattr_init(&attr);
    if (rc != 0) tep_sync_panic("condvar", "condattr_init failed");
#if !defined(__APPLE__) && !defined(_WIN32)
    rc = pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
#endif
    if (rc != 0) {
        pthread_condattr_destroy(&attr);
        tep_sync_panic("condvar", "condattr_setclock failed");
    }
    rc = pthread_cond_init(cv, &attr);
    pthread_condattr_destroy(&attr);
    if (rc != 0) tep_sync_panic("condvar", "cond_init failed");
}

static void tep_sync_copy_in(void *dst, const void *src, size_t size, const char *site) {
    if (size == 0) return;
    if (!src) tep_sync_panic(site, "null item pointer");
    memcpy(dst, src, size);
}

static void tep_sync_copy_out(void *dst, const void *src, size_t size) {
    if (size > 0 && dst) memcpy(dst, src, size);
}

// ---------------------------------------------------------------------------
// Arc / Weak
// ---------------------------------------------------------------------------
// weak starts at 1 for the implicit ref held collectively by all strong refs.
// SIZE_MAX is temporarily used as a lock sentinel on weak during arc_get_mut.
typedef struct {
    _Atomic size_t strong;
    _Atomic size_t weak;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
} TepArc;

#if UINTPTR_MAX == UINT64_MAX
// The optimized Arc projection in emit/sync.rs rounds this size up to
// the payload's ABI alignment. Other pointer widths call tep_rt_arc_data.
_Static_assert(sizeof(TepArc) == 40 && _Alignof(TepArc) == 8, "Arc payload layout");
#endif

void *tep_rt_arc_new(const void *item, size_t size, size_t align, TepDropFn drop_fn) {
    size_t data_offset = 0;
    TepArc *hdr = tep_sync_alloc_struct(sizeof(TepArc), _Alignof(TepArc), size, align, &data_offset);
    atomic_init(&hdr->strong, 1);
    atomic_init(&hdr->weak, 1);
    hdr->data_offset = data_offset;
    hdr->data_size = size;
    hdr->drop_fn = drop_fn;
    tep_sync_copy_in((unsigned char *)hdr + data_offset, item, size, "arc");
    return hdr;
}

void *tep_rt_arc_clone(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    size_t old = atomic_fetch_add_explicit(&hdr->strong, 1, memory_order_relaxed);
    if (old == 0 || old >= (size_t)PTRDIFF_MAX)
        tep_sync_panic("arc", "strong count overflow");
    return hdr;
}

void *tep_rt_arc_data(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    return (unsigned char *)hdr + hdr->data_offset;
}

size_t tep_rt_arc_strong_count(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    return atomic_load_explicit(&hdr->strong, memory_order_acquire);
}

size_t tep_rt_arc_weak_count(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    size_t w = atomic_load_explicit(&hdr->weak, memory_order_acquire);
    if (w == SIZE_MAX || w == 0) return 0;
    return w - 1;
}

void *tep_rt_arc_downgrade(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    size_t cur = atomic_load_explicit(&hdr->weak, memory_order_relaxed);
    for (;;) {
        if (cur == SIZE_MAX) {
            sched_yield();
            cur = atomic_load_explicit(&hdr->weak, memory_order_relaxed);
            continue;
        }
        if (cur >= (size_t)PTRDIFF_MAX)
            tep_sync_panic("arc", "weak count overflow");
        if (atomic_compare_exchange_weak_explicit(
                &hdr->weak, &cur, cur + 1, memory_order_acquire, memory_order_relaxed)) {
            return hdr;
        }
    }
}

void tep_rt_weak_drop(void *p) {
    if (!p) return;
    TepArc *hdr = (TepArc *)p;
    if (atomic_fetch_sub_explicit(&hdr->weak, 1, memory_order_acq_rel) == 1)
        free(hdr);
}

void tep_rt_arc_drop(void *p) {
    if (!p) return;
    TepArc *hdr = (TepArc *)p;
    if (atomic_fetch_sub_explicit(&hdr->strong, 1, memory_order_acq_rel) != 1)
        return;
    if (hdr->drop_fn) hdr->drop_fn((unsigned char *)hdr + hdr->data_offset);
    tep_rt_weak_drop(hdr);
}

void *tep_rt_arc_get_mut(void *p) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    if (atomic_load_explicit(&hdr->strong, memory_order_acquire) != 1)
        return NULL;
    // Lock weak == 1 -> SIZE_MAX so a concurrent downgrade or Weak upgrade+drop
    // cannot observe a transient (strong == 1, weak == 1) window.
    size_t expected = 1;
    if (!atomic_compare_exchange_strong_explicit(
            &hdr->weak, &expected, SIZE_MAX, memory_order_acquire, memory_order_relaxed)) {
        return NULL;
    }
    int unique = (atomic_load_explicit(&hdr->strong, memory_order_acquire) == 1);
    atomic_store_explicit(&hdr->weak, 1, memory_order_release);
    return unique ? ((unsigned char *)hdr + hdr->data_offset) : NULL;
}

int tep_rt_arc_try_unwrap(void *p, void *out) {
    if (!p) tep_sync_panic("arc", "null Arc pointer");
    TepArc *hdr = (TepArc *)p;
    size_t expected = 1;
    if (!atomic_compare_exchange_strong_explicit(
            &hdr->strong, &expected, 0, memory_order_acquire, memory_order_relaxed)) {
        return 0;
    }
    tep_sync_copy_out(out, (unsigned char *)hdr + hdr->data_offset, hdr->data_size);
    tep_rt_weak_drop(hdr);
    return 1;
}

void *tep_rt_weak_new(void) {
    return NULL;
}

void *tep_rt_weak_clone(void *p) {
    if (!p) return NULL;
    TepArc *hdr = (TepArc *)p;
    size_t old = atomic_fetch_add_explicit(&hdr->weak, 1, memory_order_relaxed);
    if (old == 0 || old >= (size_t)PTRDIFF_MAX)
        tep_sync_panic("weak", "weak count overflow");
    return hdr;
}

void *tep_rt_weak_upgrade(void *p) {
    if (!p) return NULL;
    TepArc *hdr = (TepArc *)p;
    size_t cur = atomic_load_explicit(&hdr->strong, memory_order_relaxed);
    while (cur != 0) {
        if (cur >= (size_t)PTRDIFF_MAX)
            tep_sync_panic("weak", "strong count overflow");
        if (atomic_compare_exchange_weak_explicit(
                &hdr->strong, &cur, cur + 1, memory_order_acquire, memory_order_relaxed)) {
            return hdr;
        }
    }
    return NULL;
}

size_t tep_rt_weak_strong_count(void *p) {
    if (!p) return 0;
    TepArc *hdr = (TepArc *)p;
    return atomic_load_explicit(&hdr->strong, memory_order_acquire);
}

size_t tep_rt_weak_weak_count(void *p) {
    if (!p) return 0;
    TepArc *hdr = (TepArc *)p;
    size_t s = atomic_load_explicit(&hdr->strong, memory_order_acquire);
    size_t w = atomic_load_explicit(&hdr->weak, memory_order_relaxed);
    if (s == 0 || w == SIZE_MAX || w == 0) return 0;
    return w - 1;
}

// ---------------------------------------------------------------------------
// Rc (single-threaded non-atomic refcount)
// ---------------------------------------------------------------------------
typedef struct {
    size_t strong;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
} TepRc;

void *tep_rt_rc_new(const void *item, size_t size, size_t align, TepDropFn drop_fn) {
    size_t data_offset = 0;
    TepRc *hdr = tep_sync_alloc_struct(sizeof(TepRc), _Alignof(TepRc), size, align, &data_offset);
    hdr->strong = 1;
    hdr->data_offset = data_offset;
    hdr->data_size = size;
    hdr->drop_fn = drop_fn;
    tep_sync_copy_in((unsigned char *)hdr + data_offset, item, size, "rc");
    return hdr;
}

void *tep_rt_rc_clone(void *p) {
    if (!p) tep_sync_panic("rc", "null Rc pointer");
    TepRc *hdr = (TepRc *)p;
    if (hdr->strong == 0 || hdr->strong == SIZE_MAX)
        tep_sync_panic("rc", "strong count overflow");
    hdr->strong += 1;
    return hdr;
}

void *tep_rt_rc_data(void *p) {
    if (!p) tep_sync_panic("rc", "null Rc pointer");
    TepRc *hdr = (TepRc *)p;
    return (unsigned char *)hdr + hdr->data_offset;
}

size_t tep_rt_rc_strong_count(void *p) {
    if (!p) tep_sync_panic("rc", "null Rc pointer");
    return ((TepRc *)p)->strong;
}

void tep_rt_rc_drop(void *p) {
    if (!p) return;
    TepRc *hdr = (TepRc *)p;
    if (hdr->strong == 0) tep_sync_panic("rc", "double drop");
    hdr->strong -= 1;
    if (hdr->strong != 0) return;
    if (hdr->drop_fn) hdr->drop_fn((unsigned char *)hdr + hdr->data_offset);
    free(hdr);
}

// ---------------------------------------------------------------------------
// Mutex
// ---------------------------------------------------------------------------
typedef struct {
    pthread_mutex_t mu;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
    _Atomic size_t refs;
} TepMutex;

void *tep_rt_mutex_new(const void *item, size_t size, size_t align, TepDropFn drop_fn) {
    size_t data_offset = 0;
    TepMutex *m = tep_sync_alloc_struct(sizeof(TepMutex), _Alignof(TepMutex), size, align, &data_offset);
    int rc = pthread_mutex_init(&m->mu, NULL);
    if (rc != 0) {
        free(m);
        tep_sync_panic("mutex", "mutex_init failed");
    }
    m->data_offset = data_offset;
    m->data_size = size;
    atomic_init(&m->refs, 1);
    m->drop_fn = drop_fn;
    tep_sync_copy_in((unsigned char *)m + data_offset, item, size, "mutex");
    return m;
}

void *tep_rt_mutex_lock(void *p) {
    if (!p) tep_sync_panic("mutex", "null Mutex pointer");
    TepMutex *m = (TepMutex *)p;
    if (pthread_mutex_lock(&m->mu) != 0)
        tep_sync_panic("mutex", "mutex_lock failed");
    tep_sync_retain(&m->refs);
    return (unsigned char *)m + m->data_offset;
}

void *tep_rt_mutex_try_lock(void *p) {
    if (!p) tep_sync_panic("mutex", "null Mutex pointer");
    TepMutex *m = (TepMutex *)p;
    int rc = pthread_mutex_trylock(&m->mu);
    if (rc == 0) {
        tep_sync_retain(&m->refs);
        return (unsigned char *)m + m->data_offset;
    }
    if (rc == EBUSY) return NULL;
    tep_sync_panic("mutex", "mutex_trylock failed");
}

void tep_rt_mutex_drop(void *p);

void tep_rt_mutex_unlock(void *p) {
    if (!p) tep_sync_panic("mutex", "null Mutex pointer");
    TepMutex *m = (TepMutex *)p;
    if (pthread_mutex_unlock(&m->mu) != 0)
        tep_sync_panic("mutex", "mutex_unlock failed");
    tep_rt_mutex_drop(p);
}

pthread_mutex_t *tep_rt_mutex_raw(void *p) {
    if (!p) tep_sync_panic("mutex", "null Mutex pointer");
    return &((TepMutex *)p)->mu;
}

void tep_rt_mutex_into_inner(void *p, void *out) {
    if (!p) tep_sync_panic("mutex", "null Mutex pointer");
    TepMutex *m = (TepMutex *)p;
    if (atomic_load_explicit(&m->refs, memory_order_acquire) != 1)
        tep_sync_panic("mutex", "into_inner with outstanding guard");
    tep_sync_copy_out(out, (unsigned char *)m + m->data_offset, m->data_size);
    if (pthread_mutex_destroy(&m->mu) != 0)
        tep_sync_panic("mutex", "mutex_destroy failed");
    free(m);
}

void tep_rt_mutex_drop(void *p) {
    if (!p) return;
    TepMutex *m = (TepMutex *)p;
    if (!tep_sync_last(&m->refs)) return;
    if (m->drop_fn) m->drop_fn((unsigned char *)m + m->data_offset);
    if (pthread_mutex_destroy(&m->mu) != 0)
        tep_sync_panic("mutex", "mutex_destroy failed");
    free(m);
}

// ---------------------------------------------------------------------------
// RwLock
// ---------------------------------------------------------------------------
typedef struct {
    pthread_rwlock_t rw;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
    _Atomic size_t refs;
} TepRwLock;

void *tep_rt_rwlock_new(const void *item, size_t size, size_t align, TepDropFn drop_fn) {
    size_t data_offset = 0;
    TepRwLock *rw = tep_sync_alloc_struct(sizeof(TepRwLock), _Alignof(TepRwLock), size, align, &data_offset);
    int rc = pthread_rwlock_init(&rw->rw, NULL);
    if (rc != 0) {
        free(rw);
        tep_sync_panic("rwlock", "rwlock_init failed");
    }
    rw->data_offset = data_offset;
    rw->data_size = size;
    atomic_init(&rw->refs, 1);
    rw->drop_fn = drop_fn;
    tep_sync_copy_in((unsigned char *)rw + data_offset, item, size, "rwlock");
    return rw;
}

void *tep_rt_rwlock_read(void *p) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    if (pthread_rwlock_rdlock(&rw->rw) != 0)
        tep_sync_panic("rwlock", "rwlock_rdlock failed");
    tep_sync_retain(&rw->refs);
    return (unsigned char *)rw + rw->data_offset;
}

void *tep_rt_rwlock_try_read(void *p) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    int rc = pthread_rwlock_tryrdlock(&rw->rw);
    if (rc == 0) {
        tep_sync_retain(&rw->refs);
        return (unsigned char *)rw + rw->data_offset;
    }
    if (rc == EBUSY || rc == EAGAIN) return NULL;
    tep_sync_panic("rwlock", "rwlock_tryrdlock failed");
}

void *tep_rt_rwlock_write(void *p) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    if (pthread_rwlock_wrlock(&rw->rw) != 0)
        tep_sync_panic("rwlock", "rwlock_wrlock failed");
    tep_sync_retain(&rw->refs);
    return (unsigned char *)rw + rw->data_offset;
}

void *tep_rt_rwlock_try_write(void *p) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    int rc = pthread_rwlock_trywrlock(&rw->rw);
    if (rc == 0) {
        tep_sync_retain(&rw->refs);
        return (unsigned char *)rw + rw->data_offset;
    }
    if (rc == EBUSY) return NULL;
    tep_sync_panic("rwlock", "rwlock_trywrlock failed");
}

void tep_rt_rwlock_drop(void *p);

void tep_rt_rwlock_unlock(void *p) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    if (pthread_rwlock_unlock(&rw->rw) != 0)
        tep_sync_panic("rwlock", "rwlock_unlock failed");
    tep_rt_rwlock_drop(p);
}

void tep_rt_rwlock_into_inner(void *p, void *out) {
    if (!p) tep_sync_panic("rwlock", "null RwLock pointer");
    TepRwLock *rw = (TepRwLock *)p;
    if (atomic_load_explicit(&rw->refs, memory_order_acquire) != 1)
        tep_sync_panic("rwlock", "into_inner with outstanding guard");
    tep_sync_copy_out(out, (unsigned char *)rw + rw->data_offset, rw->data_size);
    if (pthread_rwlock_destroy(&rw->rw) != 0)
        tep_sync_panic("rwlock", "rwlock_destroy failed");
    free(rw);
}

void tep_rt_rwlock_drop(void *p) {
    if (!p) return;
    TepRwLock *rw = (TepRwLock *)p;
    if (!tep_sync_last(&rw->refs)) return;
    if (rw->drop_fn) rw->drop_fn((unsigned char *)rw + rw->data_offset);
    if (pthread_rwlock_destroy(&rw->rw) != 0)
        tep_sync_panic("rwlock", "rwlock_destroy failed");
    free(rw);
}

// ---------------------------------------------------------------------------
// Condvar (CLOCK_MONOTONIC)
// ---------------------------------------------------------------------------
typedef struct {
    pthread_cond_t cv;
} TepCondvar;

void *tep_rt_condvar_new(void) {
    TepCondvar *c = malloc(sizeof(TepCondvar));
    if (!c) tep_sync_panic("condvar", "allocation failed");
    tep_sync_cond_init_monotonic(&c->cv);
    return c;
}

void tep_rt_condvar_wait(void *cv, void *mutex) {
    if (!cv) tep_sync_panic("condvar", "null Condvar pointer");
    TepCondvar *c = (TepCondvar *)cv;
    if (pthread_cond_wait(&c->cv, tep_rt_mutex_raw(mutex)) != 0)
        tep_sync_panic("condvar", "cond_wait failed");
}

int tep_rt_condvar_wait_timeout_ms(void *cv, void *mutex, uint64_t ms) {
    if (!cv) tep_sync_panic("condvar", "null Condvar pointer");
    TepCondvar *c = (TepCondvar *)cv;
    struct timespec ts;
    tep_sync_deadline(ms, &ts);
    int rc = tep_cond_wait_until(&c->cv, tep_rt_mutex_raw(mutex), &ts);
    if (rc == 0) return 0;
    if (rc == ETIMEDOUT) return 1;
    tep_sync_panic("condvar", "cond_timedwait failed");
}

void tep_rt_condvar_notify_one(void *cv) {
    if (!cv) tep_sync_panic("condvar", "null Condvar pointer");
    if (pthread_cond_signal(&((TepCondvar *)cv)->cv) != 0)
        tep_sync_panic("condvar", "cond_signal failed");
}

void tep_rt_condvar_notify_all(void *cv) {
    if (!cv) tep_sync_panic("condvar", "null Condvar pointer");
    if (pthread_cond_broadcast(&((TepCondvar *)cv)->cv) != 0)
        tep_sync_panic("condvar", "cond_broadcast failed");
}

void tep_rt_condvar_drop(void *cv) {
    if (!cv) return;
    TepCondvar *c = (TepCondvar *)cv;
    if (pthread_cond_destroy(&c->cv) != 0)
        tep_sync_panic("condvar", "cond_destroy failed");
    free(c);
}

// ---------------------------------------------------------------------------
// Barrier (reusable, generation-counted)
// ---------------------------------------------------------------------------
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    size_t count;
    size_t waiting;
    uint64_t generation;
} TepBarrier;

void *tep_rt_barrier_new(size_t count) {
    if (count == 0) tep_sync_panic("barrier", "count must be > 0");
    TepBarrier *bar = malloc(sizeof(TepBarrier));
    if (!bar) tep_sync_panic("barrier", "allocation failed");
    if (pthread_mutex_init(&bar->mu, NULL) != 0) {
        free(bar);
        tep_sync_panic("barrier", "mutex_init failed");
    }
    tep_sync_cond_init_monotonic(&bar->cv);
    bar->count = count;
    bar->waiting = 0;
    bar->generation = 0;
    return bar;
}

int tep_rt_barrier_wait(void *b) {
    if (!b) tep_sync_panic("barrier", "null Barrier pointer");
    TepBarrier *bar = (TepBarrier *)b;
    if (pthread_mutex_lock(&bar->mu) != 0)
        tep_sync_panic("barrier", "mutex_lock failed");
    uint64_t gen = bar->generation;
    bar->waiting += 1;
    if (bar->waiting == bar->count) {
        bar->waiting = 0;
        bar->generation += 1;
        int rc = pthread_cond_broadcast(&bar->cv);
        pthread_mutex_unlock(&bar->mu);
        if (rc != 0) tep_sync_panic("barrier", "cond_broadcast failed");
        return 1;
    }
    while (bar->generation == gen) {
        int rc = pthread_cond_wait(&bar->cv, &bar->mu);
        if (rc != 0) {
            pthread_mutex_unlock(&bar->mu);
            tep_sync_panic("barrier", "cond_wait failed");
        }
    }
    pthread_mutex_unlock(&bar->mu);
    return 0;
}

void tep_rt_barrier_drop(void *b) {
    if (!b) return;
    TepBarrier *bar = (TepBarrier *)b;
    if (pthread_cond_destroy(&bar->cv) != 0)
        tep_sync_panic("barrier", "cond_destroy failed");
    if (pthread_mutex_destroy(&bar->mu) != 0)
        tep_sync_panic("barrier", "mutex_destroy failed");
    free(bar);
}

// ---------------------------------------------------------------------------
// Semaphore
// ---------------------------------------------------------------------------
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    size_t permits;
    size_t refs;
    size_t waiting;
} TepSemaphore;

// All permit transitions already hold mu, so it also serializes owner
// and permit references. Only the last releaser destroys the semaphore.
static void tep_semaphore_take_locked(TepSemaphore *sem) {
    if (sem->refs >= PTRDIFF_MAX)
        tep_sync_panic("sync", "too many outstanding guards");
    ++sem->refs;
    --sem->permits;
}

void *tep_rt_semaphore_new(size_t initial) {
    TepSemaphore *s = malloc(sizeof(TepSemaphore));
    if (!s) tep_sync_panic("semaphore", "allocation failed");
    if (pthread_mutex_init(&s->mu, NULL) != 0) {
        free(s);
        tep_sync_panic("semaphore", "mutex_init failed");
    }
    tep_sync_cond_init_monotonic(&s->cv);
    s->refs = 1;
    s->waiting = 0;
    s->permits = initial;
    return s;
}

void tep_rt_semaphore_acquire(void *s) {
    if (!s) tep_sync_panic("semaphore", "null Semaphore pointer");
    TepSemaphore *sem = (TepSemaphore *)s;
    if (pthread_mutex_lock(&sem->mu) != 0)
        tep_sync_panic("semaphore", "mutex_lock failed");
    while (sem->permits == 0) {
        ++sem->waiting;
        int rc = pthread_cond_wait(&sem->cv, &sem->mu);
        --sem->waiting;
        if (rc != 0) {
            pthread_mutex_unlock(&sem->mu);
            tep_sync_panic("semaphore", "cond_wait failed");
        }
    }
    tep_semaphore_take_locked(sem);
    pthread_mutex_unlock(&sem->mu);
}

int tep_rt_semaphore_try_acquire(void *s) {
    if (!s) tep_sync_panic("semaphore", "null Semaphore pointer");
    TepSemaphore *sem = (TepSemaphore *)s;
    if (pthread_mutex_lock(&sem->mu) != 0)
        tep_sync_panic("semaphore", "mutex_lock failed");
    int ok = 0;
    if (sem->permits > 0) {
        tep_semaphore_take_locked(sem);
        ok = 1;
    }
    pthread_mutex_unlock(&sem->mu);
    return ok;
}

int tep_rt_semaphore_acquire_timeout_ms(void *s, uint64_t ms) {
    if (!s) tep_sync_panic("semaphore", "null Semaphore pointer");
    TepSemaphore *sem = (TepSemaphore *)s;
    struct timespec ts;
    tep_sync_deadline(ms, &ts);
    if (pthread_mutex_lock(&sem->mu) != 0)
        tep_sync_panic("semaphore", "mutex_lock failed");
    while (sem->permits == 0) {
        ++sem->waiting;
        int rc = tep_cond_wait_until(&sem->cv, &sem->mu, &ts);
        --sem->waiting;
        if (rc == ETIMEDOUT) {
            if (sem->permits > 0) break;
            pthread_mutex_unlock(&sem->mu);
            return 0;
        }
        if (rc != 0) {
            pthread_mutex_unlock(&sem->mu);
            tep_sync_panic("semaphore", "cond_timedwait failed");
        }
    }
    tep_semaphore_take_locked(sem);
    pthread_mutex_unlock(&sem->mu);
    return 1;
}

static void tep_semaphore_release(TepSemaphore *sem, size_t permits, int drop_ref) {
    if (pthread_mutex_lock(&sem->mu) != 0)
        tep_sync_panic("semaphore", "mutex_lock failed");
    if (permits > SIZE_MAX - sem->permits) {
        pthread_mutex_unlock(&sem->mu);
        tep_sync_panic("semaphore", "permit overflow");
    }
    sem->permits += permits;
    int rc = 0;
    if (permits && sem->waiting)
        rc = permits == 1 ? pthread_cond_signal(&sem->cv) : pthread_cond_broadcast(&sem->cv);
    int last = drop_ref && --sem->refs == 0;
    pthread_mutex_unlock(&sem->mu);
    if (rc != 0) tep_sync_panic("semaphore", "cond_signal failed");
    if (last) {
        if (pthread_cond_destroy(&sem->cv) != 0)
            tep_sync_panic("semaphore", "cond_destroy failed");
        if (pthread_mutex_destroy(&sem->mu) != 0)
            tep_sync_panic("semaphore", "mutex_destroy failed");
        free(sem);
    }
}

void tep_rt_semaphore_release(void *s, size_t permits) {
    if (!s) tep_sync_panic("semaphore", "null Semaphore pointer");
    if (permits) tep_semaphore_release(s, permits, 0);
}

void tep_rt_semaphore_permit_drop(void *s) {
    if (s) tep_semaphore_release(s, 1, 1);
}

size_t tep_rt_semaphore_available(void *s) {
    if (!s) tep_sync_panic("semaphore", "null Semaphore pointer");
    TepSemaphore *sem = (TepSemaphore *)s;
    if (pthread_mutex_lock(&sem->mu) != 0)
        tep_sync_panic("semaphore", "mutex_lock failed");
    size_t n = sem->permits;
    pthread_mutex_unlock(&sem->mu);
    return n;
}

void tep_rt_semaphore_drop(void *s) {
    if (s) tep_semaphore_release(s, 0, 1);
}

// ---------------------------------------------------------------------------
// Once
// ---------------------------------------------------------------------------
#define TEP_ONCE_UNINIT  0u
#define TEP_ONCE_RUNNING 1u
#define TEP_ONCE_DONE    2u

typedef struct {
    _Atomic unsigned state;
    pthread_mutex_t mu;
    pthread_cond_t cv;
} TepOnce;

void *tep_rt_once_new(void) {
    TepOnce *o = malloc(sizeof(TepOnce));
    if (!o) tep_sync_panic("once", "allocation failed");
    atomic_init(&o->state, TEP_ONCE_UNINIT);
    if (pthread_mutex_init(&o->mu, NULL) != 0) {
        free(o);
        tep_sync_panic("once", "mutex_init failed");
    }
    tep_sync_cond_init_monotonic(&o->cv);
    return o;
}

void tep_rt_once_call(void *o, void (*init)(void *), void *ctx) {
    if (!o) tep_sync_panic("once", "null Once pointer");
    TepOnce *once = (TepOnce *)o;
    if (atomic_load_explicit(&once->state, memory_order_acquire) == TEP_ONCE_DONE)
        return;
    if (pthread_mutex_lock(&once->mu) != 0)
        tep_sync_panic("once", "mutex_lock failed");
    unsigned st = atomic_load_explicit(&once->state, memory_order_relaxed);
    while (st == TEP_ONCE_RUNNING) {
        int rc = pthread_cond_wait(&once->cv, &once->mu);
        if (rc != 0) {
            pthread_mutex_unlock(&once->mu);
            tep_sync_panic("once", "cond_wait failed");
        }
        st = atomic_load_explicit(&once->state, memory_order_relaxed);
    }
    if (st == TEP_ONCE_DONE) {
        pthread_mutex_unlock(&once->mu);
        return;
    }
    if (!init) {
        pthread_mutex_unlock(&once->mu);
        tep_sync_panic("once", "null init callback");
    }
    atomic_store_explicit(&once->state, TEP_ONCE_RUNNING, memory_order_relaxed);
    pthread_mutex_unlock(&once->mu);

    init(ctx);

    if (pthread_mutex_lock(&once->mu) != 0)
        tep_sync_panic("once", "mutex_lock failed");
    atomic_store_explicit(&once->state, TEP_ONCE_DONE, memory_order_release);
    pthread_cond_broadcast(&once->cv);
    pthread_mutex_unlock(&once->mu);
}

int tep_rt_once_is_completed(void *o) {
    if (!o) tep_sync_panic("once", "null Once pointer");
    return atomic_load_explicit(&((TepOnce *)o)->state, memory_order_acquire) == TEP_ONCE_DONE ? 1 : 0;
}

void tep_rt_once_drop(void *o) {
    if (!o) return;
    TepOnce *once = (TepOnce *)o;
    if (pthread_cond_destroy(&once->cv) != 0)
        tep_sync_panic("once", "cond_destroy failed");
    if (pthread_mutex_destroy(&once->mu) != 0)
        tep_sync_panic("once", "mutex_destroy failed");
    free(once);
}

// ---------------------------------------------------------------------------
// OnceLock
// ---------------------------------------------------------------------------
typedef struct {
    _Atomic unsigned state;
    pthread_mutex_t mu;
    pthread_cond_t cv;
    size_t data_offset;
    size_t data_size;
    TepDropFn drop_fn;
} TepOnceLock;

void *tep_rt_oncelock_new(size_t size, size_t align, TepDropFn drop_fn) {
    size_t data_offset = 0;
    TepOnceLock *ol = tep_sync_alloc_struct(sizeof(TepOnceLock), _Alignof(TepOnceLock), size, align, &data_offset);
    atomic_init(&ol->state, TEP_ONCE_UNINIT);
    if (pthread_mutex_init(&ol->mu, NULL) != 0) {
        free(ol);
        tep_sync_panic("oncelock", "mutex_init failed");
    }
    tep_sync_cond_init_monotonic(&ol->cv);
    ol->data_offset = data_offset;
    ol->data_size = size;
    ol->drop_fn = drop_fn;
    return ol;
}

void *tep_rt_oncelock_get(void *o) {
    if (!o) tep_sync_panic("oncelock", "null OnceLock pointer");
    TepOnceLock *ol = (TepOnceLock *)o;
    if (atomic_load_explicit(&ol->state, memory_order_acquire) == TEP_ONCE_DONE)
        return (unsigned char *)ol + ol->data_offset;
    return NULL;
}

int tep_rt_oncelock_set(void *o, const void *item) {
    if (!o) tep_sync_panic("oncelock", "null OnceLock pointer");
    TepOnceLock *ol = (TepOnceLock *)o;
    if (atomic_load_explicit(&ol->state, memory_order_acquire) == TEP_ONCE_DONE)
        return 0;
    if (pthread_mutex_lock(&ol->mu) != 0)
        tep_sync_panic("oncelock", "mutex_lock failed");
    unsigned st = atomic_load_explicit(&ol->state, memory_order_relaxed);
    while (st == TEP_ONCE_RUNNING) {
        int rc = pthread_cond_wait(&ol->cv, &ol->mu);
        if (rc != 0) {
            pthread_mutex_unlock(&ol->mu);
            tep_sync_panic("oncelock", "cond_wait failed");
        }
        st = atomic_load_explicit(&ol->state, memory_order_relaxed);
    }
    if (st == TEP_ONCE_DONE) {
        pthread_mutex_unlock(&ol->mu);
        return 0;
    }
    if (ol->data_size > 0 && !item) {
        pthread_mutex_unlock(&ol->mu);
        tep_sync_panic("oncelock", "null item pointer");
    }
    if (ol->data_size > 0)
        memcpy((unsigned char *)ol + ol->data_offset, item, ol->data_size);
    atomic_store_explicit(&ol->state, TEP_ONCE_DONE, memory_order_release);
    pthread_cond_broadcast(&ol->cv);
    pthread_mutex_unlock(&ol->mu);
    return 1;
}

// Calls init(out_slot, ctx) if uninitialized. Sets *out_ptr to the stored slot
// when out_ptr is non-NULL. Returns 1 if this call ran init, 0 if already set.
int tep_rt_oncelock_get_or_init(void *o, void (*init)(void *, void *), void *ctx, void **out_ptr) {
    if (!o) tep_sync_panic("oncelock", "null OnceLock pointer");
    TepOnceLock *ol = (TepOnceLock *)o;
    void *data = (unsigned char *)ol + ol->data_offset;
    if (atomic_load_explicit(&ol->state, memory_order_acquire) == TEP_ONCE_DONE) {
        if (out_ptr) *out_ptr = data;
        return 0;
    }
    if (pthread_mutex_lock(&ol->mu) != 0)
        tep_sync_panic("oncelock", "mutex_lock failed");
    unsigned st = atomic_load_explicit(&ol->state, memory_order_relaxed);
    while (st == TEP_ONCE_RUNNING) {
        int rc = pthread_cond_wait(&ol->cv, &ol->mu);
        if (rc != 0) {
            pthread_mutex_unlock(&ol->mu);
            tep_sync_panic("oncelock", "cond_wait failed");
        }
        st = atomic_load_explicit(&ol->state, memory_order_relaxed);
    }
    if (st == TEP_ONCE_DONE) {
        pthread_mutex_unlock(&ol->mu);
        if (out_ptr) *out_ptr = data;
        return 0;
    }
    if (!init) {
        pthread_mutex_unlock(&ol->mu);
        tep_sync_panic("oncelock", "null init callback");
    }
    atomic_store_explicit(&ol->state, TEP_ONCE_RUNNING, memory_order_relaxed);
    pthread_mutex_unlock(&ol->mu);

    init(data, ctx);

    if (pthread_mutex_lock(&ol->mu) != 0)
        tep_sync_panic("oncelock", "mutex_lock failed");
    atomic_store_explicit(&ol->state, TEP_ONCE_DONE, memory_order_release);
    pthread_cond_broadcast(&ol->cv);
    pthread_mutex_unlock(&ol->mu);
    if (out_ptr) *out_ptr = data;
    return 1;
}

int tep_rt_oncelock_into_inner(void *o, void *out) {
    if (!o) tep_sync_panic("oncelock", "null OnceLock pointer");
    TepOnceLock *ol = (TepOnceLock *)o;
    int has = (atomic_load_explicit(&ol->state, memory_order_acquire) == TEP_ONCE_DONE);
    if (has) tep_sync_copy_out(out, (unsigned char *)ol + ol->data_offset, ol->data_size);
    if (pthread_cond_destroy(&ol->cv) != 0)
        tep_sync_panic("oncelock", "cond_destroy failed");
    if (pthread_mutex_destroy(&ol->mu) != 0)
        tep_sync_panic("oncelock", "mutex_destroy failed");
    free(ol);
    return has ? 1 : 0;
}

int tep_rt_oncelock_is_initialized(void *o) {
    if (!o) tep_sync_panic("oncelock", "null OnceLock pointer");
    return atomic_load_explicit(&((TepOnceLock *)o)->state, memory_order_acquire) == TEP_ONCE_DONE ? 1 : 0;
}

void tep_rt_oncelock_drop(void *o) {
    if (!o) return;
    TepOnceLock *ol = (TepOnceLock *)o;
    if (atomic_load_explicit(&ol->state, memory_order_acquire) == TEP_ONCE_DONE && ol->drop_fn)
        ol->drop_fn((unsigned char *)ol + ol->data_offset);
    if (pthread_cond_destroy(&ol->cv) != 0)
        tep_sync_panic("oncelock", "cond_destroy failed");
    if (pthread_mutex_destroy(&ol->mu) != 0)
        tep_sync_panic("oncelock", "mutex_destroy failed");
    free(ol);
}

#undef TEP_ONCE_UNINIT
#undef TEP_ONCE_RUNNING
#undef TEP_ONCE_DONE

// ---------------------------------------------------------------------------
// C11 Atomics
// ---------------------------------------------------------------------------
// Ordering codes: 0=relaxed, 1=acquire, 2=release, 3=acq_rel, 4=seq_cst.
#define TEP_SYNC_RMW_SWITCH(fn, atom, val, order, out) do {                  \
    switch (order) {                                                         \
        case 0: (out) = fn((atom), (val), memory_order_relaxed); break;      \
        case 1: (out) = fn((atom), (val), memory_order_acquire); break;      \
        case 2: (out) = fn((atom), (val), memory_order_release); break;      \
        case 3: (out) = fn((atom), (val), memory_order_acq_rel); break;      \
        case 4: (out) = fn((atom), (val), memory_order_seq_cst); break;      \
        default: tep_sync_panic("atomic", "invalid RMW ordering");           \
    }                                                                        \
} while (0)

#define TEP_SYNC_CAS_SWITCH(fn, atom, expected, new_val, succ, fail, ok) do { \
    if ((unsigned)(succ) > 4u || (unsigned)(fail) > 4u)                       \
        tep_sync_panic("atomic", "invalid CAS ordering");                     \
    switch ((succ) * 8 + (fail)) {                                            \
        case 0 * 8 + 0: (ok) = fn((atom), (expected), (new_val), memory_order_relaxed, memory_order_relaxed); break; \
        case 1 * 8 + 0: (ok) = fn((atom), (expected), (new_val), memory_order_acquire, memory_order_relaxed); break; \
        case 1 * 8 + 1: (ok) = fn((atom), (expected), (new_val), memory_order_acquire, memory_order_acquire); break; \
        case 2 * 8 + 0: (ok) = fn((atom), (expected), (new_val), memory_order_release, memory_order_relaxed); break; \
        case 3 * 8 + 0: (ok) = fn((atom), (expected), (new_val), memory_order_acq_rel, memory_order_relaxed); break; \
        case 3 * 8 + 1: (ok) = fn((atom), (expected), (new_val), memory_order_acq_rel, memory_order_acquire); break; \
        case 4 * 8 + 0: (ok) = fn((atom), (expected), (new_val), memory_order_seq_cst, memory_order_relaxed); break; \
        case 4 * 8 + 1: (ok) = fn((atom), (expected), (new_val), memory_order_seq_cst, memory_order_acquire); break; \
        case 4 * 8 + 4: (ok) = fn((atom), (expected), (new_val), memory_order_seq_cst, memory_order_seq_cst); break; \
        default: tep_sync_panic("atomic", "invalid CAS ordering");            \
    }                                                                         \
} while (0)

#define TEP_SYNC_DEFINE_ATOMIC_BASE(name, T)                                  \
_Static_assert(sizeof(_Atomic(T)) == sizeof(T), "atomic size mismatch");      \
T tep_rt_atomic_##name##_load(const void *slot, int order) {                  \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    const _Atomic(T) *atom = (const _Atomic(T) *)slot;                        \
    switch (order) {                                                          \
        case 0: return atomic_load_explicit(atom, memory_order_relaxed);      \
        case 1: return atomic_load_explicit(atom, memory_order_acquire);      \
        case 4: return atomic_load_explicit(atom, memory_order_seq_cst);      \
        default: tep_sync_panic("atomic", "invalid load ordering");           \
    }                                                                         \
}                                                                             \
void tep_rt_atomic_##name##_store(void *slot, T val, int order) {             \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    switch (order) {                                                          \
        case 0: atomic_store_explicit(atom, val, memory_order_relaxed); break;\
        case 2: atomic_store_explicit(atom, val, memory_order_release); break;\
        case 4: atomic_store_explicit(atom, val, memory_order_seq_cst); break;\
        default: tep_sync_panic("atomic", "invalid store ordering");          \
    }                                                                         \
}                                                                             \
T tep_rt_atomic_##name##_swap(void *slot, T val, int order) {                 \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    T prev;                                                                   \
    TEP_SYNC_RMW_SWITCH(atomic_exchange_explicit, atom, val, order, prev);    \
    return prev;                                                              \
}                                                                             \
int tep_rt_atomic_##name##_cas(void *slot, T current, T new_val,              \
                               int success_order, int failure_order,          \
                               T *out_prev) {                                 \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    T expected = current;                                                     \
    _Bool ok = 0;                                                             \
    TEP_SYNC_CAS_SWITCH(atomic_compare_exchange_strong_explicit, atom,        \
                        &expected, new_val, success_order, failure_order, ok);\
    if (out_prev) *out_prev = expected;                                       \
    return ok ? 1 : 0;                                                        \
}                                                                             \
int tep_rt_atomic_##name##_cas_weak(void *slot, T current, T new_val,         \
                                    int success_order, int failure_order,     \
                                    T *out_prev) {                            \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    T expected = current;                                                     \
    _Bool ok = 0;                                                             \
    TEP_SYNC_CAS_SWITCH(atomic_compare_exchange_weak_explicit, atom,          \
                        &expected, new_val, success_order, failure_order, ok);\
    if (out_prev) *out_prev = expected;                                       \
    return ok ? 1 : 0;                                                        \
}                                                                             \
int tep_rt_atomic_##name##_is_lock_free(void) {                               \
    _Atomic(T) dummy;                                                         \
    atomic_init(&dummy, (T)0);                                                \
    return atomic_is_lock_free(&dummy) ? 1 : 0;                               \
}

#define TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, op, c11_fn)                  \
T tep_rt_atomic_##name##_fetch_##op(void *slot, T val, int order) {           \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    T prev;                                                                   \
    TEP_SYNC_RMW_SWITCH(c11_fn, atom, val, order, prev);                      \
    return prev;                                                              \
}

#define TEP_SYNC_DEFINE_ATOMIC_MINMAX(name, T, op, cmp)                       \
T tep_rt_atomic_##name##_fetch_##op(void *slot, T val, int order) {           \
    if (!slot) tep_sync_panic("atomic", "null atomic slot");                  \
    if ((unsigned)order > 4u)                                                 \
        tep_sync_panic("atomic", "invalid RMW ordering");                     \
    _Atomic(T) *atom = (_Atomic(T) *)slot;                                    \
    T cur = atomic_load_explicit(atom, memory_order_relaxed);                 \
    for (;;) {                                                                \
        T desired = (val cmp cur) ? val : cur;                                \
        _Bool ok = 0;                                                         \
        switch (order) {                                                      \
            case 0: ok = atomic_compare_exchange_weak_explicit(atom, &cur, desired, memory_order_relaxed, memory_order_relaxed); break; \
            case 1: ok = atomic_compare_exchange_weak_explicit(atom, &cur, desired, memory_order_acquire, memory_order_relaxed); break; \
            case 2: ok = atomic_compare_exchange_weak_explicit(atom, &cur, desired, memory_order_release, memory_order_relaxed); break; \
            case 3: ok = atomic_compare_exchange_weak_explicit(atom, &cur, desired, memory_order_acq_rel, memory_order_relaxed); break; \
            case 4: ok = atomic_compare_exchange_weak_explicit(atom, &cur, desired, memory_order_seq_cst, memory_order_relaxed); break; \
            default: tep_sync_panic("atomic", "invalid RMW ordering");        \
        }                                                                     \
        if (ok) return cur;                                                   \
    }                                                                         \
}

#define TEP_SYNC_DEFINE_ATOMIC_INT(name, T)                                   \
TEP_SYNC_DEFINE_ATOMIC_BASE(name, T)                                          \
TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, add, atomic_fetch_add_explicit)      \
TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, sub, atomic_fetch_sub_explicit)      \
TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, and, atomic_fetch_and_explicit)      \
TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, or,  atomic_fetch_or_explicit)       \
TEP_SYNC_DEFINE_ATOMIC_FETCH_OP(name, T, xor, atomic_fetch_xor_explicit)      \
TEP_SYNC_DEFINE_ATOMIC_MINMAX(name, T, min, <)                                \
TEP_SYNC_DEFINE_ATOMIC_MINMAX(name, T, max, >)

TEP_SYNC_DEFINE_ATOMIC_BASE(bool, uint8_t)
TEP_SYNC_DEFINE_ATOMIC_INT(i32, int32_t)
TEP_SYNC_DEFINE_ATOMIC_INT(i64, int64_t)
TEP_SYNC_DEFINE_ATOMIC_INT(u32, uint32_t)
TEP_SYNC_DEFINE_ATOMIC_INT(u64, uint64_t)
TEP_SYNC_DEFINE_ATOMIC_INT(isize, ptrdiff_t)
TEP_SYNC_DEFINE_ATOMIC_INT(usize, size_t)
TEP_SYNC_DEFINE_ATOMIC_BASE(ptr, void *)

#undef TEP_SYNC_DEFINE_ATOMIC_INT
#undef TEP_SYNC_DEFINE_ATOMIC_MINMAX
#undef TEP_SYNC_DEFINE_ATOMIC_FETCH_OP
#undef TEP_SYNC_DEFINE_ATOMIC_BASE
#undef TEP_SYNC_CAS_SWITCH
#undef TEP_SYNC_RMW_SWITCH

void tep_rt_atomic_fence(int order) {
    switch (order) {
        case 0: atomic_thread_fence(memory_order_relaxed); break;
        case 1: atomic_thread_fence(memory_order_acquire); break;
        case 2: atomic_thread_fence(memory_order_release); break;
        case 3: atomic_thread_fence(memory_order_acq_rel); break;
        case 4: atomic_thread_fence(memory_order_seq_cst); break;
        default: tep_sync_panic("atomic", "invalid fence ordering");
    }
}

void tep_rt_atomic_compiler_fence(int order) {
    switch (order) {
        case 0: atomic_signal_fence(memory_order_relaxed); break;
        case 1: atomic_signal_fence(memory_order_acquire); break;
        case 2: atomic_signal_fence(memory_order_release); break;
        case 3: atomic_signal_fence(memory_order_acq_rel); break;
        case 4: atomic_signal_fence(memory_order_seq_cst); break;
        default: tep_sync_panic("atomic", "invalid compiler fence ordering");
    }
}
