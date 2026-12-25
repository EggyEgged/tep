// Single-threaded allocation for a linear memory or board-provided region.
// A board provider defines tep_heap_start() and tep_heap_end() as uintptr_t.
// Neither the region nor the allocator may be shared with interrupt handlers.
// Keep a sorted free list, coalesce adjacent blocks and never wrap an address.
#define TEP_BROWSER 1
#include <stdint.h>
#include <stddef.h>
#include <limits.h>

#ifdef TEP_BOARD
extern uintptr_t tep_heap_start(void);
extern uintptr_t tep_heap_end(void);
#else
extern unsigned char __heap_base;
#endif
typedef struct Block {
    size_t size;
    struct Block *next;
} Block;
#define HEADER ((sizeof(Block) + 15u) & ~(size_t)15u)
static Block *available;
static uintptr_t end;

void *memcpy(void *dst, const void *src, size_t n) {
    unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < n; ++i) d[i] = s[i];
    return dst;
}
void *memset(void *dst, int c, size_t n) {
    unsigned char *d = dst;
    for (size_t i = 0; i < n; ++i) d[i] = c;
    return dst;
}
void *memmove(void *dst, const void *src, size_t n) {
    if ((uintptr_t)dst <= (uintptr_t)src) return memcpy(dst, src, n);
    unsigned char *d = dst;
    const unsigned char *s = src;
    while (n) { --n; d[n] = s[n]; }
    return dst;
}
int memcmp(const void *a, const void *b, size_t n) {
    const unsigned char *p = a, *q = b;
    for (size_t i = 0; i < n; ++i) if (p[i] != q[i]) return p[i] - q[i];
    return 0;
}

static void merge(Block *left) {
    Block *right = left->next;
    if (right && (uintptr_t)left + left->size == (uintptr_t)right) {
        left->size += right->size;
        left->next = right->next;
    }
}

// As with C free, p must be null or a live allocation base.
void tep_free(void *p) {
    if (!p) return;
    Block *b = (Block *)((uintptr_t)p - HEADER), *prev = NULL;
    Block **link = &available;
    while (*link && (uintptr_t)*link < (uintptr_t)b) {
        prev = *link;
        link = &prev->next;
    }
    b->next = *link;
    *link = b;
    merge(b);
    if (prev) merge(prev);
}

void *tep_alloc(size_t n) {
    if (n > PTRDIFF_MAX) return NULL;
    size_t size = (((n ? n : 1) + 15) & ~(size_t)15) + HEADER;
    for (Block **link = &available; *link; link = &(*link)->next) {
        Block *b = *link;
        if (b->size < size) continue;
        if (b->size - size >= HEADER + 16) {
            Block *tail = (Block *)((uintptr_t)b + size);
            tail->size = b->size - size;
            tail->next = b->next;
            b->size = size;
            *link = tail;
        } else *link = b->next;
        return (void *)((uintptr_t)b + HEADER);
    }
#ifdef TEP_BOARD
    if (!end) {
        uintptr_t base = tep_heap_start();
        if (base == 0 || base > UINTPTR_MAX - 15) return NULL;
        end = (base + 15) & ~(uintptr_t)15;
    }
    if (size > UINTPTR_MAX - end || end + size > tep_heap_end()) return NULL;
#else
    if (!end) end = ((uintptr_t)&__heap_base + 15) & ~(size_t)15;
    if (size > UINTPTR_MAX - end) return NULL;
    size_t pages = 1 + (end + size - 1) / 65536;
    size_t current = __builtin_wasm_memory_size(0);
    if (pages > current && __builtin_wasm_memory_grow(0, pages - current) == SIZE_MAX)
        return NULL;
#endif
    Block *b = (Block *)end;
    end += size;
    b->size = size;
    return (void *)((uintptr_t)b + HEADER);
}
static void *realloc(void *p, size_t n) {
    if (!p) return tep_alloc(n);
    size_t old = ((Block *)((uintptr_t)p - HEADER))->size - HEADER;
    if (n <= old) return p;
    void *next = tep_alloc(n);
    if (next) { memcpy(next, p, old); tep_free(p); }
    return next;
}
#define malloc tep_alloc
#define free tep_free

#ifdef TEP_BOARD
extern _Noreturn void tep_rt_panic(const char *, const char *, size_t);
#else
_Noreturn void tep_rt_panic(const char *site, const char *message, size_t len) {
    (void)site; (void)message; (void)len;
    __builtin_trap();
}
#endif
int tep_rt_equal(const char *a, size_t an, const char *b, size_t bn) {
    return an == bn && (!an || !memcmp(a, b, an));
}

#include "numeric.inc"
#include "buffer.inc"
#include "text.inc"
