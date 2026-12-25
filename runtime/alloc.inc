#include "buffer.inc"

// Explicit hosted storage has a separate allocation domain from Vec and Box.
// Store the release callback alongside each block so changing defaults cannot
// mismatch the allocator. Never invoke user code while holding the registry lock.
#if defined(_WIN32)
static SRWLOCK tep_storage_mu = SRWLOCK_INIT;
static void storage_lock(void) { AcquireSRWLockExclusive(&tep_storage_mu); }
static void storage_unlock(void) { ReleaseSRWLockExclusive(&tep_storage_mu); }
#elif defined(__wasi__) && !defined(__wasm_threads__)
// WASI Preview 1 modules run on one thread.
static void storage_lock(void) {}
static void storage_unlock(void) {}
#else
#include <pthread.h>
static pthread_mutex_t tep_storage_mu = PTHREAD_MUTEX_INITIALIZER;
static void storage_lock(void) { pthread_mutex_lock(&tep_storage_mu); }
static void storage_unlock(void) { pthread_mutex_unlock(&tep_storage_mu); }
#endif
typedef void *(*TepAllocate)(size_t, size_t);
typedef int32_t (*TepRelease)(void *);
typedef struct TepStorage {
    void *base;
    size_t extent;
    TepRelease release;
    struct TepStorage *next;
} TepStorage;
static TepStorage *tep_storage;
static TepAllocate tep_default_allocate;
static TepRelease tep_default_release;

void tep_rt_set_allocator(TepAllocate allocate, TepRelease release) {
    storage_lock();
    tep_default_allocate = allocate;
    tep_default_release = release;
    storage_unlock();
}

void *tep_rt_allocate_in(size_t size, size_t align, TepAllocate allocate, TepRelease release) {
    if (!size || size > PTRDIFF_MAX || !align || align > PTRDIFF_MAX ||
        (align & (align - 1))) return NULL;
    TepStorage *block = malloc(sizeof(*block));
    if (!block) return NULL;
    void *base = NULL;
    if (allocate) {
        base = allocate(size, align);
#if defined(_WIN32)
    } else {
        base = _aligned_malloc(size, align);
#else
    } else if (posix_memalign(&base, align < sizeof(void *) ? sizeof(void *) : align, size)) {
        base = NULL;
#endif
    }
    if (!base) {
        free(block);
        return NULL;
    }
    if ((uintptr_t)base % align)
        tep_rt_panic("allocator", "misaligned block", sizeof("misaligned block") - 1);
    storage_lock();
    *block = (TepStorage){base, size, release, tep_storage};
    tep_storage = block;
    storage_unlock();
    return base;
}

void *tep_rt_aligned_alloc(size_t size, size_t align) {
    storage_lock();
    TepAllocate allocate = tep_default_allocate;
    TepRelease release = tep_default_release;
    storage_unlock();
    return tep_rt_allocate_in(size, align, allocate, release);
}

size_t tep_rt_remaining(const void *address) {
    size_t length = 0;
    uintptr_t p = (uintptr_t)address;
    storage_lock();
    for (TepStorage *b = tep_storage; b; b = b->next) {
        uintptr_t start = (uintptr_t)b->base;
        if (p >= start && p - start < b->extent) {
            length = b->extent - (p - start);
            break;
        }
    }
    storage_unlock();
    return length;
}

void tep_rt_aligned_free(void *base) {
    if (!base) return;
    storage_lock();
    TepStorage **link = &tep_storage;
    while (*link && (*link)->base != base) link = &(*link)->next;
    TepStorage *block = *link;
    if (block) *link = block->next;
    storage_unlock();
    if (!block)
        tep_rt_panic("deallocate", "unknown allocation base", sizeof("unknown allocation base") - 1);
    TepRelease release = block->release;
    free(block);
    if (!release) {
#ifdef _WIN32
        _aligned_free(base);
#else
        free(base);
#endif
    }
    else if (release(base))
        tep_rt_panic("deallocate", "allocator release failed", sizeof("allocator release failed") - 1);
}
