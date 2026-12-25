#include "transform.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

struct Sink {
    uint8_t bytes[256];
    size_t used;
};

static void append(struct Sink *sink, uint8_t byte) {
    assert(sink && sink->used < sizeof sink->bytes);
    sink->bytes[sink->used++] = byte;
}

static uint8_t invert(uint8_t byte) {
    return (uint8_t)~byte;
}

int main(int argc, char **argv) {
    struct Sink sink = {0};
    const uint8_t input[] = {0, 0x7f, 0xff};
    assert(tep_transform(input, sizeof input, &sink, invert, append) == 0);
    assert(sink.used == 3 && sink.bytes[0] == 255 && sink.bytes[1] == 128 && sink.bytes[2] == 0);
    assert(tep_transform(NULL, 1, &sink, invert, append) == 1);
    assert(tep_transform(NULL, 0, NULL, invert, append) == 0);

    uint8_t (*upper)(uint8_t) = tep_uppercase();
    assert(upper(0xff) == 0xff && upper('c') == 'C');
    sink.used = 0;
    const char *text = argc > 1 ? argv[1] : "Hello, tep!";
    size_t n = strlen(text);
    if (n > sizeof sink.bytes) return 2;
    if (tep_transform((const uint8_t *)text, n, &sink, upper, append)) return 3;
    fwrite(sink.bytes, 1, sink.used, stdout);
    putchar('\n');

    uint8_t report[96];
    int len = tep_report(report, sizeof report, -7, UINT16_MAX, 2.5f);
    assert(len == (int)strlen((char *)report));
    assert(strcmp((char *)report, "status=-7 bytes=65535 weight=2.5") == 0);
    assert(tep_report(report, 3, -7, UINT16_MAX, 2.5f) == len && report[2] == 0);
    assert(tep_report(report, sizeof report, 0, (uint16_t)sink.used, 1.5f) > 0);
    puts((char *)report);
}
