#include <stddef.h>
#include <stdint.h>

// Same caller obligations and status codes as tests/ffi/count.tep.
int32_t tep_count_byte(const uint8_t *data, size_t len, uint8_t wanted, size_t *out) {
    if (!out) return 1;
    if (!len) {
        *out = 0;
        return 0;
    }
    if (!data) return 1;
    if (len > SIZE_MAX / 2) return 2;
    size_t found = 0;
    for (size_t i = 0; i < len; ++i) {
        if (data[i] == wanted) ++found;
    }
    *out = found;
    return 0;
}
