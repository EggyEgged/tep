// Standalone sanitizer oracle for every native width, including signed keys.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { unsigned char *data; size_t len, cap; } TepBuffer;
#ifdef TEP_TEST_PAR_SORT
// Reuse every sequential test and its independent key oracle. Link with host.c.
#define TEP_PAR_TEST(bits) \
    void tep_rt_par_sort##bits(unsigned char *, size_t, unsigned); \
    void tep_rt_dedup##bits(TepBuffer *, unsigned); \
    static void tep_rt_sort##bits(TepBuffer *v, unsigned sign) { \
        tep_rt_par_sort##bits(v->data, v->len, sign); \
    }
TEP_PAR_TEST(8)
TEP_PAR_TEST(16)
TEP_PAR_TEST(32)
TEP_PAR_TEST(64)
#undef TEP_PAR_TEST
#else
#include "../../runtime/sort.inc"
#endif

static uint64_t state = 0x3c6ef372fe94f82bull;
static uint64_t next_u64(void) {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    return state;
}

static int compare(const void *x, const void *y) {
    uint64_t a = *(const uint64_t *)x, b = *(const uint64_t *)y;
    return (a > b) - (a < b);
}

static void check(size_t width, unsigned negative, size_t n, unsigned mode) {
    uint64_t *oracle = malloc((n + 1) * sizeof(*oracle));
    TepBuffer v = {malloc((n + 1) * width), n, n + 1};
    assert(v.data && oracle);
    uint64_t mask = UINT64_MAX >> (64 - 8 * width);
    uint64_t sign = negative ? UINT64_C(1) << (8 * width - 1) : 0;
    memset(v.data + n * width, 0x5a, width);
    for (size_t i = 0; i < n; ++i) {
        uint64_t x = next_u64();
        switch (mode) {
        case 0: x = i; break;
        case 1: x = n - i; break;
        case 2: x = (i < n / 2 ? i : n - i); break;
        case 3: x %= 1024; break;
        case 4: x %= 1025; break;
        case 5: x = x % 32 ? 0 : mask; break;
        case 6: x = mask; break;
        case 7: x = x % 30 - 15; break;
        case 8: x = i % 2 ? i / 2 : n / 2 + i / 2; break;
        case 9: x = i % 99 ? i : x; break;
        case 10: x = (i + n / 3) % n; break;
        case 11: x = x % (n + 1) - n / 2; break;
        case 12: x = x % 262144; break;
        }
        oracle[i] = (x & mask) ^ sign;
        if (width == 1) v.data[i] = (uint8_t)x;
        if (width == 2) ((uint16_t *)v.data)[i] = (uint16_t)x;
        if (width == 4) ((uint32_t *)v.data)[i] = (uint32_t)x;
        if (width == 8) ((uint64_t *)v.data)[i] = x;
    }
    qsort(oracle, n, sizeof(*oracle), compare);
    if (width == 1) tep_rt_sort8(&v, negative);
    if (width == 2) tep_rt_sort16(&v, negative);
    if (width == 4) tep_rt_sort32(&v, negative);
    if (width == 8) tep_rt_sort64(&v, negative);
    assert(v.len == n && v.cap == n + 1);
    for (size_t i = 0; i < n; ++i) {
        uint64_t got = width == 1 ? v.data[i] :
                       width == 2 ? ((uint16_t *)v.data)[i] :
                       width == 4 ? ((uint32_t *)v.data)[i] :
                                    ((uint64_t *)v.data)[i];
        assert((got ^ sign) == oracle[i]);
    }
    if (width == 1) tep_rt_dedup8(&v, negative);
    if (width == 2) tep_rt_dedup16(&v, negative);
    if (width == 4) tep_rt_dedup32(&v, negative);
    if (width == 8) tep_rt_dedup64(&v, negative);
    size_t j = 0;
    for (size_t i = 0; i < n; ++i) {
        if (i && oracle[i] == oracle[i - 1]) continue;
        uint64_t got = width == 1 ? v.data[j] :
                       width == 2 ? ((uint16_t *)v.data)[j] :
                       width == 4 ? ((uint32_t *)v.data)[j] :
                                    ((uint64_t *)v.data)[j];
        assert((got ^ sign) == oracle[i]);
        ++j;
    }
    assert(v.len == j && v.cap == n + 1);
    for (size_t i = 0; i < width; ++i) assert(v.data[n * width + i] == 0x5a);
    free(v.data);
    free(oracle);
}

int main(void) {
    unsigned tests = 0;
    size_t edges[] = {63,64,65,127,128,129,255,256,257,511,512,513,1023,1024,1025,4096,65537};
    for (size_t width = 1; width <= 8; width *= 2) {
        for (unsigned negative = 0; negative < 2; ++negative) {
            check(width, negative, 262144, 12);
            ++tests;
            for (unsigned mode = 0; mode < 14; ++mode) {
                for (size_t n = 0; n <= 42; ++n) {
                    check(width, negative, n, mode);
                    ++tests;
                }
                for (size_t j = 0; j < sizeof(edges)/sizeof(*edges); ++j) {
                    check(width, negative, edges[j], mode);
                    ++tests;
                }
                for (int j = 0; j < 25; ++j) {
                    check(width, negative, next_u64() % 3000, mode);
                    ++tests;
                }
            }
        }
    }
    printf("%u integer-sort cases passed\n", tests);
}
