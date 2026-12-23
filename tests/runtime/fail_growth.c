// Linked only into the isolated allocation-failure fixture. The vector's
// initial growth is the program's sole call to realloc.
#include <stddef.h>
void *__wrap_realloc(void *old, size_t size) {
    (void)old;
    (void)size;
    return NULL;
}
