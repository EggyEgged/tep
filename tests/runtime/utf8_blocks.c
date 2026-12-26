// Independent comparison against the original scalar decoder. Exact-sized
// allocations make a block load past the end visible under ASan.
#include "../../runtime/host.c"
#include <assert.h>

static size_t cases;
static void check(const unsigned char *bytes, size_t len) {
    unsigned char *p = malloc(len ? len : 1);
    assert(p);
    if (len) memcpy(p, bytes, len);
    size_t i = 0;
    int valid = 1;
    while (i < len) {
        if (decode(p, len, &i) == UINT32_MAX) {
            valid = 0;
            break;
        }
    }
    assert(tep_rt_valid_utf8(p, len) == valid);
    free(p);
    cases++;
}

int main(void) {
    unsigned char s[128];
    memset(s, 'x', sizeof s);
    for (size_t n = 0; n <= sizeof s; n++) check(s, n);
    // Every possible two-byte sequence straddles a block boundary.
    for (unsigned pair = 0; pair < 65536; ++pair) {
        s[15] = (unsigned char)(pair >> 8);
        s[16] = (unsigned char)pair;
        check(s, 17);
        check(s, 48);
    }
    static const unsigned char lead[] = {0xe0, 0xe1, 0xed, 0xef, 0xf0, 0xf1, 0xf4, 0xf5};
    for (size_t off = 0; off < 32; off++) {
        for (size_t j = 0; j < sizeof lead; j++) {
            for (unsigned b = 0; b < 256; b++) {
                memset(s, 'x', sizeof s);
                size_t width = lead[j] < 0xf0 ? 3 : 4;
                memset(s + off, 0x80, width);
                s[off] = lead[j];
                s[off + 1] = (unsigned char)b;
                check(s, off + width - 1);
                check(s, off + width);
                check(s, 63);
            }
        }
    }
    uint32_t seed = 5903;
    for (unsigned k = 0; k < 50000; k++) {
        size_t len = 0;
        while (len < 120) {
            seed = 1664525u * seed + 1013904223u;
            uint32_t c = seed % 0x110000;
            if (c < 0xd800 || c > 0xdfff) len += encode((char *)s + len, c);
        }
        check(s, len);
        s[seed % len] ^= (unsigned char)(seed >> 24);
        check(s, len);
    }
    printf("%zu UTF-8 checks passed\n", cases);
}
