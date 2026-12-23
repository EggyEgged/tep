#include "count.h"
#include <assert.h>
#include <stdint.h>

int main(void) {
    const uint8_t data[] = {2, 1, 2};
    size_t out = 99;
    assert(tep_count_byte(NULL, 0, 2, &out) == 0 && out == 0);
    out = 99;
    assert(tep_count_byte(NULL, 3, 2, &out) == 1 && out == 99);
    assert(tep_count_byte(data, sizeof data, 2, &out) == 0 && out == 2);
    assert(tep_count_byte(data, sizeof data, 2, NULL) == 1);
    out = 99;
    assert(tep_count_byte(data, SIZE_MAX, 2, &out) == 2 && out == 99);
    return 0;
}
