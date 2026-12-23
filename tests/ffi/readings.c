#include "readings.h"
#include <assert.h>
#include <stddef.h>

int main(void) {
    struct Batch b = {.active = 1, .records = {{0}, {9, 10, 2}, {99, 12, 3}}};
    assert(tep_alignment() == _Alignof(struct Batch));
    assert(tep_value_offset() == offsetof(struct Reading, value));
    assert(tep_set(&b, -500) == sizeof b);
    assert(b.active == 1 && b.records[1].channel == 2);
    assert(b.records[1].tick == 456 && b.records[1].value == -500);
    assert(b.records[0].value == 0 && b.records[2].tick == 99);
    return 0;
}
