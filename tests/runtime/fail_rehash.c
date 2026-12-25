// First insertion allocates the flat slot table (cap 8). Fail the single
// allocation requested by try_reserve(17) (cap 32) at FAIL_AT=2.
#include <stdlib.h>
static unsigned calls;
void *__real_realloc(void *, size_t);
void *__wrap_realloc(void *old, size_t size) {
    if (++calls == strtoul(getenv("FAIL_AT"), NULL, 10)) return NULL;
    return __real_realloc(old, size);
}
