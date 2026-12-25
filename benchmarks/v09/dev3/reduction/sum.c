#include <stdint.h>
#include <stddef.h>

// The driver bounds the absolute sum by 2^55 and starts at zero.
int64_t wide_sum(const int32_t *data, size_t n, int64_t initial) {
    for (size_t i = 0; i < n; i++) initial += data[i];
    return initial;
}
