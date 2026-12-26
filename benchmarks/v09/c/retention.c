#include <stdint.h>
#include <stdlib.h>
#include <string.h>
extern void observe(const uint8_t *, size_t);

typedef struct { uint8_t *data; size_t len; } Body;

size_t retention(size_t skew, size_t n, size_t seed) {
    uint8_t *source = malloc(65536);
    Body *cache = calloc(1024, sizeof(*cache));
    if (!source || !cache) abort();
    for (size_t i = 0; i < 65536; i++) source[i] = (uint8_t)(i + seed);
    uint32_t x = (uint32_t)seed;
    for (size_t i = 0; i < n; i++) {
        x = x * 1664525u + 1013904223u;
        size_t slot = x >> 22;
        if (skew && (x & 7)) slot &= 63;
        size_t size = 1 + ((x >> 6) & 65535);
        uint8_t *body = malloc(size);
        if (!body) abort();
        memcpy(body, source, size);
        observe(body, size);
        free(cache[slot].data);
        cache[slot] = (Body){body, size};
    }
    size_t total = 0;
    for (size_t i = 0; i < 1024; i++) {
        size_t len = cache[i].len;
        if (len) total += len * cache[i].data[len - 1];
        free(cache[i].data);
    }
    free(cache);
    free(source);
    return total;
}
