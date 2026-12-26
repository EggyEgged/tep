// All views use byte lengths. Only the file reader accepts unvalidated bytes.
#ifndef TEP_BROWSER
#include <errno.h>
#endif
typedef struct { const unsigned char *data; size_t len; } TepView;

static int ascii_space(unsigned char c) {
    return c == 32 || (c >= 9 && c <= 13);
}
void tep_rt_trim(const unsigned char *data, size_t n, TepView *out) {
    size_t start = 0;
    while (start < n && ascii_space(data[start])) ++start;
    while (start < n && ascii_space(data[n - 1])) --n;
    *out = (TepView){data + start, n - start};
}
void tep_rt_line(const unsigned char *data, size_t n, size_t *cursor, TepView *out) {
    size_t start = *cursor, end = start;
    while (end < n && data[end] != '\n') ++end;
    *cursor = end < n ? end + 1 : end;
    if (end < n && end > start && data[end - 1] == '\r') --end;
    *out = (TepView){data + start, end - start};
}

static uint32_t decode(const unsigned char *data, size_t n, size_t *cursor) {
    if (*cursor >= n) return UINT32_MAX;
    unsigned char first = data[(*cursor)++];
    if (first < 128) return first;
    if (first < 194 || first > 244) return UINT32_MAX;
    unsigned more = first < 224 ? 1 : first < 240 ? 2 : 3;
    if (more > n - *cursor) return UINT32_MAX;
    uint32_t scalar = first & (0x3f >> more);
    for (unsigned j = 0; j < more; ++j) {
        unsigned char b = data[(*cursor)++];
        if ((b & 0xc0) != 0x80) return UINT32_MAX;
        scalar = (scalar << 6) | (b & 63);
    }
    if ((more == 2 && scalar < 2048) || (more == 3 && scalar < 65536) ||
        (scalar >= 0xd800 && scalar <= 0xdfff) || scalar > 0x10ffff) return UINT32_MAX;
    return scalar;
}
// Byte validation does not need decoded scalar values. In each complete
// block, every lead must be followed by exactly its continuation mask.
// Only E0, ED, F0 and F4 restrict the value of the second byte.
#if defined(__SSE2__) && !defined(TEP_BROWSER)
#include <emmintrin.h>
static unsigned byte_mask_gt(__m128i biased, int boundary) {
    return (unsigned)_mm_movemask_epi8(_mm_cmpgt_epi8(biased, _mm_set1_epi8((char)(boundary - 128))));
}
static unsigned byte_mask_eq(__m128i bytes, int value) {
    return (unsigned)_mm_movemask_epi8(_mm_cmpeq_epi8(bytes, _mm_set1_epi8((char)value)));
}
#endif

int tep_rt_valid_utf8(const unsigned char *data, size_t n) {
    size_t i = 0;
#if defined(__SSE2__) && !defined(TEP_BROWSER)
    unsigned carry = 0;
    // Retain one byte of lookahead even for the final lane.
    for (; n - i > 16; i += 16) {
        __m128i b = _mm_loadu_si128((const __m128i *)(data + i));
        unsigned high = (unsigned)_mm_movemask_epi8(b);
        if (!(high | carry)) continue;
        __m128i bias = _mm_set1_epi8(-128);
        __m128i v = _mm_xor_si128(b, bias);
        unsigned leads = byte_mask_gt(v, 0xbf);
        unsigned three = byte_mask_gt(v, 0xdf);
        unsigned four = byte_mask_gt(v, 0xef);
        unsigned need = carry | (leads << 1) | (three << 2) | (four << 3);
        if ((need & 0xffff) != (high ^ leads) || leads != byte_mask_gt(v, 0xc1)
                || byte_mask_gt(v, 0xf4)) return 0;
        carry = need >> 16;
        if (three) {
            __m128i next = _mm_loadu_si128((const __m128i *)(data + i + 1));
            next = _mm_xor_si128(next, bias);
            unsigned a0 = byte_mask_gt(next, 0x9f), b90 = byte_mask_gt(next, 0x8f);
            if ((byte_mask_eq(b, 0xe0) & ~a0) | (byte_mask_eq(b, 0xed) & a0)
                    | (byte_mask_eq(b, 0xf0) & ~b90) | (byte_mask_eq(b, 0xf4) & b90)) return 0;
        }
    }
    while (carry) {
        if (i == n || (data[i++] & 0xc0) != 0x80) return 0;
        carry >>= 1;
    }
#else
    while (n - i >= 8) {
        uint64_t chunk;
        memcpy(&chunk, data + i, sizeof chunk);
        if (chunk & UINT64_C(0x8080808080808080)) {
            if (decode(data, n, &i) == UINT32_MAX) return 0;
        } else i += 8;
    }
#endif
    // No continuation is pending here. Two possibly overlapping loads
    // cover the entire 8..16-byte tail without reading past either end.
    if (n - i >= 8) {
        uint64_t first, last;
        memcpy(&first, data + i, sizeof first);
        memcpy(&last, data + n - sizeof last, sizeof last);
        if (!((first | last) & UINT64_C(0x8080808080808080))) return 1;
    }
    while (i < n)
        if (decode(data, n, &i) == UINT32_MAX) return 0;
    return 1;
}

uint32_t tep_rt_char_next(const unsigned char *data, size_t n, size_t *cursor) {
    uint32_t scalar = decode(data, n, cursor);
    if (scalar == UINT32_MAX) tep_rt_panic("chars", "invalid UTF-8", 13);
    return scalar;
}

#ifndef TEP_BROWSER
void tep_rt_io_error(unsigned err, int code) {
    const char *s = strerror(code);
    write_line(err, s, strlen(s));
}
void tep_rt_fmt_io_error(TepBuffer *v, int code) {
    const char *s = strerror(code);
    tep_rt_fmt_text(v, s, strlen(s));
}
#endif

#if defined(__linux__) && !defined(TEP_BROWSER)
// A nonempty, valid UTF-8 needle starts on a leading byte. A complete
// byte match therefore proves both scalar boundaries. SIZE_MAX is never
// a valid index of a nonempty match. No NUL terminators are required.
size_t tep_rt_find(const unsigned char *text, size_t n, const unsigned char *needle, size_t k) {
    if (!k) return 0;
    if (k > n) return SIZE_MAX;
    const unsigned char *p = memchr(text, needle[0], n - k + 1);
    if (!p) return SIZE_MAX;
    if (k == 1 || !memcmp(p + 1, needle + 1, k - 1)) return (size_t)(p - text);
    // Delegate dense or repeated prefixes to the libc substring algorithm.
    ++p;
    p = memmem(p, n - (size_t)(p - text), needle, k);
    return p ? (size_t)(p - text) : SIZE_MAX;
}
#endif
