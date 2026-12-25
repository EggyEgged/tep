#define _GNU_SOURCE
#ifdef __linux__
#define _FILE_OFFSET_BITS 64
#define _TIME_BITS 64
#elif defined(__APPLE__)
#define _DARWIN_C_SOURCE
#elif defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#endif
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

#include "numeric.inc"

void tep_rt_char(unsigned err, uint32_t c) {
    char buf[4];
    size_t n = encode(buf, c);
    write_line(err, buf, n);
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
#if defined(_WIN32)
static long tep_online_cpus(void) { return (long)GetActiveProcessorCount(ALL_PROCESSOR_GROUPS); }
#elif !defined(__wasi__)
static long tep_online_cpus(void) { return sysconf(_SC_NPROCESSORS_ONLN); }
#endif
#if defined(_WIN32)
#include "windows.inc"
#elif !defined(__wasi__)
#ifdef __APPLE__
#include "darwin.inc"
#else
#define tep_cond_wait_until pthread_cond_timedwait
#endif
#include "net.inc"
#include "tls.inc"
#include "process.inc"
#include "sync.inc"
#include "thread.inc"
#include "channel.inc"
#include "async.inc"
#include "par.inc"
#include "async_io.inc"
#endif
#ifndef __wasi__
#include "dynamic.inc"
#endif
