// Measure a sustained, single-thread, sequential copy well beyond LLC.
// Count one read and one write. No claim about cache write-allocate traffic.
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static long long now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

int main(void) {
    const size_t n = 64 * 1024 * 1024;
    unsigned char *a = malloc(n), *b = malloc(n);
    if (!a || !b) return 1;
    memset(a, 17, n);
    memset(b, 0, n);
    for (int i = -2; i < 20; i++) {
        a[n - 1] = (unsigned char)i;
        long long start = now();
        memcpy(b, a, n);
        __asm__ volatile("" : : "r"(b) : "memory");
        long long ns = now() - start;
        if (memcmp(a, b, n)) abort();
        if (i >= 0) printf("%lld\n", ns);
    }
    free(b);
    free(a);
}
