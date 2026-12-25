// Linux differential harness. Observe allocations and inject deterministic
// failures without changing the code of the loop or its arithmetic.
#include <stdio.h>
#include <stdlib.h>

extern void loops(size_t, size_t, size_t, size_t, size_t);
void *__real_realloc(void *, size_t);
void *__real_malloc(size_t);
static size_t requests, fail_at;

static int fail_request(size_t n) {
    printf("alloc %zu\n", n);
    fflush(stdout);
    return ++requests == fail_at;
}

// Clang can lower realloc(NULL, n) to malloc(n).
void *__wrap_malloc(size_t n) {
    return fail_request(n) ? NULL : __real_malloc(n);
}

void *__wrap_realloc(void *old, size_t n) {
    return fail_request(n) ? NULL : __real_realloc(old, n);
}

int main(int argc, char **argv) {
    if (argc != 7 || sizeof(size_t) != 8) return 2;
    size_t args[6];
    for (int i = 0; i < 6; ++i) args[i] = strtoull(argv[i + 1], NULL, 10);
    fail_at = args[5];
    loops(args[0], args[1], args[2], args[3], args[4]);
    return 0;
}
