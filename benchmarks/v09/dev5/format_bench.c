// A reused output buffer with both cheap and difficult conversions.
// Link separately against each runtime, without LTO.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct { unsigned char *data; size_t len, cap; } TepBuffer;
extern int tep_rt_buffer(TepBuffer *, size_t, size_t);
extern void tep_rt_free(void *);
extern void tep_rt_fmt_float(TepBuffer *, double, unsigned);

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    unsigned kind = (unsigned)strtoul(argv[1], NULL, 10);
    unsigned count = (unsigned)strtoul(argv[2], NULL, 10);
    TepBuffer b;
    if (!tep_rt_buffer(&b, 64, 1)) return 1;
    uint32_t state = 905;
    uint64_t hash = 0;
    for (unsigned i = 0; i < count; ++i) {
        state = state * 1664525 + 1013904223;
        double x = (int32_t)state;
        switch (kind == 3 ? (i % 3) : kind) {
            case 0: break;
            case 1: x /= 512; break;
            case 2: x /= 371; break;
            default: return 2;
        }
        b.len = 0;
        tep_rt_fmt_float(&b, x, 0);
        for (size_t k = 0; k < b.len; ++k) hash = hash * 33 + b.data[k];
    }
    printf("%llu\n", (unsigned long long)hash);
    tep_rt_free(b.data);
}
