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
