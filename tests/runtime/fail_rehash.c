// First insertion allocates a directory, counts and a bucket. Fail exactly
// one subsequent allocation in the preflight of the larger table.
#include <stdlib.h>
static unsigned calls;
void *__real_realloc(void *, size_t);
void *__wrap_realloc(void *old, size_t size) {
    if (++calls == strtoul(getenv("FAIL_AT"), NULL, 10)) return NULL;
    return __real_realloc(old, size);
}
