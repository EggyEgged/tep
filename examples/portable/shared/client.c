#include "stats.h"
#include <assert.h>
#include <stdio.h>

static int16_t center(uint8_t x) { return (int16_t)x - 128; }

int main(void) {
    const uint8_t data[] = {0, 128, 129, 255};
    struct Stats out = {0};
    assert(summarize(data, sizeof data, center, &out) == 0);
    assert(out.length == sizeof data && out.sum == 128);
    assert(summarize(NULL, 1, center, &out) == -1);
    puts("C ABI passed");
}
