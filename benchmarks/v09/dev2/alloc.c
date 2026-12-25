// Linux/glibc allocation census for the four allocation APIs imported by tep.
// Use only on isolated probe processes. No Rust allocator or driver changes.
#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

#ifdef SELF_TEST
int main(int argc, char **argv) {
    (void)argv;
    if (argc == 1) return 0;
    void *x = malloc(17), *y = calloc(3, 13), *z = NULL;
    x = realloc(x, 101);
    if (!x || !y || posix_memalign(&z, 64, 200) || (uintptr_t)z % 64) return 1;
    free(x);
    free(y);
    free(z);
    return 0;
}
#else
#include <stdatomic.h>

extern void *__libc_malloc(size_t);
extern void *__libc_calloc(size_t, size_t);
extern void *__libc_realloc(void *, size_t);
extern void *__libc_memalign(size_t, size_t);

static _Atomic size_t requests, bytes;

static void *record(void *ptr, size_t size) {
    if (ptr) {
        atomic_fetch_add_explicit(&requests, 1, memory_order_relaxed);
        atomic_fetch_add_explicit(&bytes, size, memory_order_relaxed);
    }
    return ptr;
}

void *malloc(size_t size) {
    return record(__libc_malloc(size), size);
}
void *calloc(size_t count, size_t size) {
    return record(__libc_calloc(count, size), count * size);
}
void *realloc(void *ptr, size_t size) {
    return record(__libc_realloc(ptr, size), size);
}
int posix_memalign(void **out, size_t align, size_t size) {
    if (align < sizeof(void *) || (align & (align - 1))) return EINVAL;
    int saved = errno;
    void *ptr = __libc_memalign(align, size);
    errno = saved;
    if (!ptr) return ENOMEM;
    *out = record(ptr, size);
    return 0;
}

__attribute__((destructor)) static void report(void) {
    // Arguments are read before the reporting machinery can allocate.
    dprintf(2, "\nTEP_ALLOC %zu %zu\n", requests, bytes);
}
#endif
