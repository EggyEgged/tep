// All views use byte lengths. Only the file reader accepts unvalidated bytes.
#include <errno.h>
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

int tep_rt_read_text(const unsigned char *path, size_t len, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (len == SIZE_MAX || memchr(path, 0, len)) return EINVAL;
    char *name = malloc(len + 1);
    if (!name) return ENOMEM;
    memcpy(name, path, len);
    name[len] = '\0';
    FILE *stream = fopen(name, "rb");
    int error = stream ? 0 : (errno ? errno : EIO);
    free(name);
    if (!stream) return error;
    unsigned char chunk[8192];
    size_t n;
    while ((n = fread(chunk, 1, sizeof chunk, stream)) != 0) {
        if (!tep_rt_append(out, chunk, n, 1)) { error = ENOMEM; break; }
    }
    if (ferror(stream) && !error) error = errno ? errno : EIO;
    if (fclose(stream) && !error) error = errno ? errno : EIO;
    size_t cursor = 0;
    while (!error && cursor < out->len) {
        if (decode(out->data, out->len, &cursor) == UINT32_MAX) error = EILSEQ;
    }
    if (error) {
        tep_rt_free(out->data);
        tep_rt_buffer(out, 0, 1);
    }
    return error;
}

void tep_rt_io_error(unsigned err, int code) {
    const char *s = strerror(code);
    write_line(err, s, strlen(s));
}
void tep_rt_fmt_io_error(TepBuffer *v, int code) {
    const char *s = strerror(code);
    tep_rt_fmt_text(v, s, strlen(s));
}
