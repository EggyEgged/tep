// Specializations of the two comparator-free Vec sorts. Equal integer keys
// are bit-identical, so arbitrary permutations among them are stable too.
// Select a width at compile time so the linker can discard unused copies.
#ifndef TEP_SORT_TYPE
#define TEP_SORT_TYPE uint8_t
#define TEP_SORT_FN(f) f##8
#include "sort.inc"
#undef TEP_SORT_FN
#undef TEP_SORT_TYPE
#define TEP_SORT_TYPE uint16_t
#define TEP_SORT_FN(f) f##16
#include "sort.inc"
#undef TEP_SORT_FN
#undef TEP_SORT_TYPE
#define TEP_SORT_TYPE uint32_t
#define TEP_SORT_FN(f) f##32
#include "sort.inc"
#undef TEP_SORT_FN
#undef TEP_SORT_TYPE
#define TEP_SORT_TYPE uint64_t
#define TEP_SORT_FN(f) f##64
#include "sort.inc"
#undef TEP_SORT_FN
#undef TEP_SORT_TYPE
#else

// All comparisons use the unsigned key x ^ sign, including across zero.
// The standard permits accessing an integer via its unsigned counterpart.
#define KEY(x) ((TEP_SORT_TYPE)((x) ^ sign))
// Keep the bounded histogram out of short and wide-key sort frames.
static __attribute__((noinline)) void TEP_SORT_FN(sort_dense)(TEP_SORT_TYPE *a, size_t n, TEP_SORT_TYPE sign,
                                    TEP_SORT_TYPE min, size_t span) {
    uint32_t counts[sizeof(*a) == 1 ? 256 : 1024];
    memset(counts, 0, (span + 1) * sizeof(*counts));
    for (size_t i = 0; i < n; ++i) ++counts[KEY(a[i]) - min];
    for (size_t i = 0; i <= span; ++i) {
        TEP_SORT_TYPE value = KEY(min + i);
        for (uint32_t left = counts[i]; left; --left) *a++ = value;
    }
}

// In-place MSD radix for ranges too wide for one histogram. Each bucket
// spans at most 1024 consecutive keys. Within a bucket, count the low digit
// directly. Move each item to its final bucket at most once, using the known
// endpoint to skip values already in place.
static void TEP_SORT_FN(sort_radix)(TEP_SORT_TYPE *a, size_t n, TEP_SORT_TYPE sign,
                                    TEP_SORT_TYPE min, size_t span) {
    uint32_t end[256] = {0}, next[256];
    size_t buckets = 1 + (span >> 10);
    for (size_t i = 0; i < n; ++i) ++end[(KEY(a[i]) - min) >> 10];
    uint32_t sum = 0;
    for (size_t b = 0; b < buckets; ++b) {
        next[b] = sum;
        sum += end[b];
        end[b] = sum;
    }
    size_t base = 0;
    for (size_t b = 0; b < buckets; ++b) {
        size_t i = next[b];
        while (i < end[b]) {
            TEP_SORT_TYPE value = a[i];
            size_t dest = (KEY(value) - min) >> 10;
            if (dest == b) ++i;
            else {
                size_t j = next[dest]++;
                a[i] = a[j];
                a[j] = value;
            }
        }
        if (i > base + 1) {
            size_t last = b + 1 == buckets ? span & 1023 : 1023;
            TEP_SORT_FN(sort_dense)(a + base, i - base, sign, min + (b << 10), last);
        }
        base = i;
    }
}

// A bounded number of bad splits leads to an in-place heapsort. The loop
// first builds the heap, then pulls each maximum into the sorted suffix.
static void TEP_SORT_FN(sort_fallback)(TEP_SORT_TYPE *a, size_t n, TEP_SORT_TYPE sign) {
    size_t parent = n / 2;
    while (n > 1) {
        if (parent) --parent;
        else {
            TEP_SORT_TYPE root = a[0];
            a[0] = a[--n];
            a[n] = root;
        }
        size_t i = parent;
        TEP_SORT_TYPE value = a[i];
        while (i < n / 2) {
            size_t child = 2 * i + 1;
            if (child + 1 < n && KEY(a[child]) < KEY(a[child + 1])) ++child;
            if (KEY(value) >= KEY(a[child])) break;
            a[i] = a[child];
            i = child;
        }
        a[i] = value;
    }
}

// Shared by the sequential and parallel drivers. The two partitions
// contain keys strictly below the pivot and keys at least as large.
static inline size_t TEP_SORT_FN(sort_split)(TEP_SORT_TYPE *a, size_t n,
                                              TEP_SORT_TYPE sign, TEP_SORT_TYPE pivot) {
    // Hold one value out of the array. After each step [0,j) is less
    // than the pivot, [j,i) is greater or equal, and i is the new hole.
    TEP_SORT_TYPE first = a[0];
    size_t j = 0;
    for (size_t i = 1; i < n; ++i) {
        TEP_SORT_TYPE value = a[i];
        a[i - 1] = a[j];
        a[j] = value;
        j += KEY(value) < pivot;
    }
    a[n - 1] = a[j];
    a[j] = first;
    j += KEY(first) < pivot;
    return j;
}

static inline TEP_SORT_TYPE TEP_SORT_FN(sort_pivot)(TEP_SORT_TYPE *a, size_t n,
                                                     TEP_SORT_TYPE sign) {
    TEP_SORT_TYPE x = KEY(a[0]), y = KEY(a[n / 2]), z = KEY(a[n - 1]);
    TEP_SORT_TYPE lo = x < y ? x : y, hi = x > y ? x : y;
    TEP_SORT_TYPE pivot = z < lo ? lo : z > hi ? hi : z;
    return pivot;
}

static void TEP_SORT_FN(sort_part)(TEP_SORT_TYPE *a, size_t n, TEP_SORT_TYPE sign,
                                   unsigned budget) {
    while (n > 20) {
        if (!budget) {
            TEP_SORT_FN(sort_fallback)(a, n, sign);
            return;
        }
        TEP_SORT_TYPE pivot = TEP_SORT_FN(sort_pivot)(a, n, sign);
        size_t j = TEP_SORT_FN(sort_split)(a, n, sign, pivot);
        if (j < n / 8 || n - j < n / 8) --budget;
        if (!j) {
            // No smaller values: finish all copies of the minimum at once.
            for (size_t i = 0; i < n; ++i) {
                if (KEY(a[i]) == pivot) {
                    a[i] = a[j];
                    a[j++] = KEY(pivot);
                }
            }
            a += j;
            n -= j;
        } else if (j < n - j) {
            TEP_SORT_FN(sort_part)(a, j, sign, budget);
            a += j;
            n -= j;
        } else {
            TEP_SORT_FN(sort_part)(a + j, n - j, sign, budget);
            n = j;
        }
    }
    for (size_t i = 1; i < n; ++i) {
        TEP_SORT_TYPE value = a[i];
        size_t j = i;
        while (j && KEY(value) < KEY(a[j - 1])) {
            a[j] = a[j - 1];
            --j;
        }
        a[j] = value;
    }
}

static void TEP_SORT_FN(sort_reverse)(TEP_SORT_TYPE *a, size_t n) {
    for (size_t j = 0; j < n / 2; ++j) {
        TEP_SORT_TYPE value = a[j];
        a[j] = a[n - j - 1];
        a[n - j - 1] = value;
    }
}

void TEP_SORT_FN(tep_rt_sort)(TepBuffer *v, unsigned is_signed) {
    TEP_SORT_TYPE *a = (TEP_SORT_TYPE *)v->data;
    TEP_SORT_TYPE sign = is_signed ? (TEP_SORT_TYPE)(UINT64_C(1) << (8 * sizeof(*a) - 1)) : 0;
    size_t n = v->len;
    if (n < 2) return;
    size_t i = 1;
    while (i < n && a[i] == a[0]) ++i;
    if (i == n) return;
    if (KEY(a[i]) < KEY(a[0])) {
        while (++i < n && KEY(a[i]) <= KEY(a[i - 1])) {}
        if (i == n) {
            TEP_SORT_FN(sort_reverse)(a, n);
            return;
        }
    } else {
        while (++i < n && KEY(a[i]) >= KEY(a[i - 1])) {}
        if (i == n) return;
        // Two ascending runs whose ranges do not overlap need only rotate.
        if (KEY(a[n - 1]) <= KEY(a[0])) {
            size_t j = i;
            while (++j < n && KEY(a[j]) >= KEY(a[j - 1])) {}
            if (j == n) {
                TEP_SORT_FN(sort_reverse)(a, i);
                TEP_SORT_FN(sort_reverse)(a + i, n - i);
                TEP_SORT_FN(sort_reverse)(a, n);
                return;
            }
        }
    }
    if (n >= 128 && n <= UINT32_MAX) {
        TEP_SORT_TYPE min = KEY(a[0]), max = min;
        for (size_t j = 1; j < n; ++j) {
            TEP_SORT_TYPE value = KEY(a[j]);
            if (value < min) min = value;
            if (value > max) max = value;
        }
        uint64_t span = max - min;
        if (span < 1024 && span <= n) {
            TEP_SORT_FN(sort_dense)(a, n, sign, min, (size_t)span);
            return;
        }
        if (span >= 1024 && span < (256u << 10) && span / 2 <= n) {
            TEP_SORT_FN(sort_radix)(a, n, sign, min, (size_t)span);
            return;
        }
    }
    unsigned budget = 0;
    for (size_t len = n; len > 1; len >>= 1) ++budget;
    TEP_SORT_FN(sort_part)(a, n, sign, budget);
}
// Keep the first value in each consecutive run. The output cursor never
// overtakes the input, and the tail contains no owners or destructors.
void TEP_SORT_FN(tep_rt_dedup)(TepBuffer *v, unsigned is_signed) {
    (void)is_signed;
    if (!v->len) return;
    TEP_SORT_TYPE *a = (TEP_SORT_TYPE *)v->data;
    size_t n = 1;
    TEP_SORT_TYPE last = a[0];
    for (size_t i = 1; i < v->len; ++i) {
        TEP_SORT_TYPE x = a[i];
        a[n] = x;
        n += x != last;
        last = x;
    }
    v->len = n;
}
#undef KEY
#endif
