// Separate Linux/glibc census. Link only into the untimed image. The fixed
// table avoids recursion into the measured allocator. Never use its RSS.
#define _GNU_SOURCE
#include <malloc.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern uint64_t KERNEL(uint64_t, uint64_t, uint64_t);
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
void *__real_realloc(void *, size_t);
int __real_posix_memalign(void **, size_t, size_t);
void __real_free(void *);
void *__real_memcpy(void *, const void *, size_t);
void *__real_memmove(void *, const void *, size_t);

enum { CAP = 1 << 17 };
typedef struct { void *ptr; size_t n; } Entry;
static Entry table[CAP];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static size_t live, peak, usable, peak_usable, slack, calls, requested, resizes;
static size_t moved, unknown, depth, used;
static _Atomic size_t copied;
static _Thread_local uintptr_t caller;

static size_t hash(void *p) {
    return ((uintptr_t)p * UINT64_C(11400714819323198485)) >> (64 - 17);
}
static size_t find(void *p) {
    size_t i = hash(p);
    while (table[i].ptr && table[i].ptr != p) i = (i + 1) % CAP;
    return i;
}
static void add(void *p, size_t n) {
    calls++;
    requested += n;
    if (!p) return;
    size_t i = find(p);
    if (table[i].ptr || ++used >= CAP) abort();
    table[i] = (Entry){p, n};
    live += n;
    usable += malloc_usable_size(p);
    if (live > peak) peak = live;
    if (usable > peak_usable) peak_usable = usable;
    if (usable - live > slack) slack = usable - live;
}
static size_t take(void *p) {
    if (!p) return 0;
    size_t i = find(p);
    if (!table[i].ptr) { unknown++; return 0; }
    size_t n = table[i].n;
    live -= n;
    usable -= malloc_usable_size(p);
    used--;
    table[i].ptr = NULL;
    // Reinsert the tail of the probe cluster after a deletion.
    for (size_t j = (i+1)%CAP; table[j].ptr; j = (j+1)%CAP) {
        Entry e = table[j];
        table[j].ptr = NULL;
        table[find(e.ptr)] = e;
    }
    return n;
}
static inline void sample_stack(void) {
    uintptr_t sp = (uintptr_t)__builtin_frame_address(0) + 16;
    if (caller > sp && caller - sp > depth) depth = caller - sp;
}
void observe(const uint8_t *p, size_t n) {
    __asm__ volatile("" : : "r"(p), "r"(n) : "memory");
    if (caller) sample_stack();
}
void *__wrap_malloc(size_t n) {
    pthread_mutex_lock(&lock);
    sample_stack();
    void *p = __real_malloc(n);
    add(p, n);
    pthread_mutex_unlock(&lock);
    return p;
}
void *__wrap_calloc(size_t count, size_t n) {
    pthread_mutex_lock(&lock);
    sample_stack();
    void *p = __real_calloc(count, n);
    add(p, count*n);
    pthread_mutex_unlock(&lock);
    return p;
}
int __wrap_posix_memalign(void **out, size_t a, size_t n) {
    pthread_mutex_lock(&lock);
    sample_stack();
    int rc = __real_posix_memalign(out, a, n);
    add(rc ? NULL : *out, n);
    pthread_mutex_unlock(&lock);
    return rc;
}
void *__wrap_realloc(void *old, size_t n) {
    pthread_mutex_lock(&lock);
    sample_stack();
    uintptr_t address = (uintptr_t)old;
    size_t before = take(old);
    resizes += !!old;
    void *p = __real_realloc(old, n);
    if (n && !p) abort(); // failed resize still owns old storage
    if (p && (uintptr_t)p != address) moved += before < n ? before : n;
    add(p, n);
    pthread_mutex_unlock(&lock);
    return p;
}
void __wrap_free(void *p) {
    pthread_mutex_lock(&lock);
    take(p);
    __real_free(p);
    pthread_mutex_unlock(&lock);
}
void *__wrap_memcpy(void *dst, const void *src, size_t n) {
    atomic_fetch_add_explicit(&copied, n, memory_order_relaxed);
    return __real_memcpy(dst, src, n);
}
void *__wrap_memmove(void *dst, const void *src, size_t n) {
    atomic_fetch_add_explicit(&copied, n, memory_order_relaxed);
    return __real_memmove(dst, src, n);
}
int main(int argc, char **argv) {
    if (argc != 6) return 2;
    size_t id = strtoull(argv[1], NULL, 10), n = strtoull(argv[2], NULL, 10);
    size_t seed = strtoull(argv[3], NULL, 10), want = strtoull(argv[4], NULL, 10);
    size_t rounds = strtoull(argv[5], NULL, 10);
    __asm__ volatile("mov %%rsp, %0" : "=r"(caller) : : "memory");
    for (size_t i = 0; i < rounds; i++)
        if (KERNEL(id, n, seed) != want) return 3;
    pthread_mutex_lock(&lock);
    struct mallinfo2 m = mallinfo2();
    printf("%zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu %zu\n",
           calls, requested, peak, live, peak_usable, slack, resizes, moved,
           (size_t)copied, depth, unknown, m.arena, m.uordblks, m.hblkhd,
           m.fordblks - m.keepcost);
    pthread_mutex_unlock(&lock);
}
