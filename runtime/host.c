#define _GNU_SOURCE
#define _POSIX_C_SOURCE 200809L
// Hosted primitives. All arguments at this boundary are scalars or explicit byte spans.
// The caller supplies valid UTF-8 except where an API explicitly requests raw bytes.
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

_Noreturn void tep_rt_panic(const char *site, const char *message, size_t len) {
    fputs("panic at ", stderr);
    fputs(site, stderr);
    fputs(": ", stderr);
    if (len) fwrite(message, 1, len, stderr);
    fputc('\n', stderr);
    fflush(stderr);
    abort();
}

static void write_line(unsigned err, const char *bytes, size_t n) {
    FILE *out = err ? stderr : stdout;
    if ((n && fwrite(bytes, 1, n, out) != n) || fputc('\n', out) == EOF || fflush(out))
        tep_rt_panic("print", "write failed", 12);
}

void tep_rt_text(unsigned err, const char *bytes, size_t n) {
    write_line(err, bytes, n);
}

int tep_rt_equal(const char *a, size_t an, const char *b, size_t bn) {
    return an == bn && (!an || !memcmp(a, b, an));
}

static size_t encode(char *s, uint32_t c) {
    if (c < 0x80) { s[0] = (char)c; return 1; }
    size_t len = c < 0x800 ? 2 : c < 0x10000 ? 3 : 4;
    for (size_t i = len - 1; i; --i) {
        s[i] = (char)(0x80 | (c & 63));
        c >>= 6;
    }
    s[0] = (char)((len == 2 ? 0xc0 : len == 3 ? 0xe0 : 0xf0) | c);
    return len;
}

void tep_rt_char(unsigned err, uint32_t c) {
    char buf[4];
    size_t n = encode(buf, c);
    write_line(err, buf, n);
}

// Pass the magnitude as two words to avoid target ABI classification of i128.
static size_t decimal(char *buf, uint64_t low, uint64_t high, unsigned negative) {
    __uint128_t n = ((__uint128_t)high << 64) | low;
    char tmp[40];
    size_t i = 0, j = 0;
    do {
        tmp[i++] = (char)('0' + n % 10);
        n /= 10;
    } while (n);
    if (negative) buf[j++] = '-';
    while (i) buf[j++] = tmp[--i];
    return j;
}

void tep_rt_int(unsigned err, uint64_t low, uint64_t high, unsigned negative) {
    char buf[40];
    size_t n = decimal(buf, low, high, negative);
    write_line(err, buf, n);
}

void tep_rt_float(unsigned err, double x, unsigned single) {
    char buf[64];
    int n = snprintf(buf, sizeof buf, single ? "%.9g" : "%.17g", x);
    if (n < 0 || (size_t)n >= sizeof buf) tep_rt_panic("print", "format failed", 13);
    write_line(err, buf, (size_t)n);
}
#include "alloc.inc"
#include "text.inc"
#include "io.inc"
#include "net.inc"
#include "tls.inc"
#include "process.inc"
#include "sync.inc"
#include "thread.inc"
#include "channel.inc"
#include "async.inc"
#include "par.inc"
#include "async_io.inc"
