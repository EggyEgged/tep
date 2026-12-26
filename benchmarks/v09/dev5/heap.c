// Extend the dev.4 client-owned allocation census at the two glibc boundaries
// used by the file controls. Internal libc scratch space stays out of scope.
#include "../dev4/heap.c"
#include <stdarg.h>

int __wrap_asprintf(char **out, const char *format, ...) {
    va_list args;
    va_start(args, format);
    int n = vasprintf(out, format, args);
    va_end(args);
    if (n >= 0) {
        pthread_mutex_lock(&lock);
        sample_stack();
        add(*out, (size_t)n + 1); // the returned string, including NUL
        pthread_mutex_unlock(&lock);
    }
    return n;
}

ssize_t __real___getdelim(char **, size_t *, int, FILE *);
ssize_t __wrap___getdelim(char **line, size_t *capacity, int delim, FILE *in) {
    // glibc may resize and invalidate the old pointer. Detach it before
    // entering libc. Reattach unchanged storage without billing a new call.
    pthread_mutex_lock(&lock);
    uintptr_t old = (uintptr_t)*line;
    size_t before = take(*line);
    ssize_t n = __real___getdelim(line, capacity, delim, in);
    if (*line) {
        sample_stack();
        add(*line, *capacity);
        if (old && old == (uintptr_t)*line && before == *capacity) {
            calls--;
            requested -= before;
        } else if (old) {
            resizes++;
            if (old != (uintptr_t)*line) moved += before < *capacity ? before : *capacity;
        }
    }
    pthread_mutex_unlock(&lock);
    return n;
}
