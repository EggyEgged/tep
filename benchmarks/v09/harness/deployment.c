// Build one artifact per define. The measured inputs are valid ASCII arguments,
// in-bounds initialized Wasm byte spans and finite Julia-set coordinates.
#if defined(EMPTY)
int main(void) { return 0; }
#elif defined(ARGS)
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    char **items = malloc((size_t)argc * sizeof *items);
    if (!items) abort();
    for (int i = 0; i < argc; i++) {
        items[i] = strdup(argv[i]);
        if (!items[i]) abort();
    }
    size_t bytes = 0;
    for (int i = 0; i < argc; i++) bytes += strlen(items[i]);
    printf("%zu\n", bytes);
    for (int i = 0; i < argc; i++) free(items[i]);
    free(items);
    return 0;
}
#elif defined(TRACE)
int tep_trace(void) {
    const _Bool levels[] = {1,0,1,1,1,0,0,0};
    _Bool high = 0;
    int pending = 0, result = 0;
    for (int tick = 1; tick <= 8; tick++) {
        _Bool level = levels[tick - 1];
        if (level == high) pending = 0;
        else if (++pending == 3) {
            pending = 0;
            high = level;
            result = high ? tick * 10 : result + tick;
        }
    }
    return result;
}
#elif defined(BROWSER)
extern void record_sum(int value);

int add(int a, int b) {
    int sum;
    if (__builtin_add_overflow(a, b, &sum)) __builtin_trap();
    record_sum(sum);
    return sum;
}

unsigned count(const unsigned char *data, unsigned length, unsigned char byte) {
    unsigned total = 0;
    for (unsigned i = 0; i < length; i++) total += data[i] == byte;
    return total;
}

int escape(double x, double y, double cx, double cy) {
    int n = 0;
    while (n < 96 && x * x + y * y <= 4.0) {
        double next = x * x - y * y + cx;
        y = 2.0 * x * y + cy;
        x = next;
        n++;
    }
    return n;
}
#else
#error "Specify an artifact"
#endif
