// Allow both C compilers the same adaptive algorithm and inline the dispatch.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
typedef struct { unsigned char *data; size_t len, cap; } TepBuffer;
#include "../../../runtime/sort.inc"

uint64_t collections(uint64_t which, uint64_t n, uint64_t x) {
    uint64_t *a = malloc(n * sizeof(*a));
    if (n && !a) abort();
    for (uint64_t i = 0; i < n; ++i) {
        x = x * UINT64_C(6364136223846793005) + UINT64_C(1442695040888963407);
        switch (which) {
        case 1: a[i] = i; break;
        case 2: a[i] = n - i; break;
        case 3: a[i] = i % 251 ? i : x % n; break;
        case 4: a[i] = x >> 59; break;
        case 5: a[i] = x & 15 ? 0 : x; break;
        case 6: a[i] = i > n / 2 ? n - i : i; break;
        case 7: a[i] = (i + n / 4) % n; break;
        default: a[i] = x;
        }
    }
    TepBuffer v = {(unsigned char *)a, n, n};
    tep_rt_sort64(&v, 0);
    uint64_t total = 0;
    for (uint64_t i = 0; i < n; ++i) total += a[i] * (i + 1);
    free(a);
    return total;
}
