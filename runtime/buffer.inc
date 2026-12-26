// Owned buffer helpers. The compiler supplies alignment <= max_align_t, valid
// element storage and the exact stride. No element destructor is called here.
typedef struct {
    unsigned char *data;
    size_t len;
    size_t cap;
} TepBuffer;

static _Alignas(16) unsigned char empty_storage;

static int grow(TepBuffer *v, size_t extra, size_t stride) {
    if (extra > SIZE_MAX - v->len) return 0;
    size_t need = v->len + extra;
    if (need <= v->cap) return 1;
    if (stride == 0) {
        v->cap = SIZE_MAX;
        return 1;
    }
    size_t limit = (size_t)PTRDIFF_MAX / stride;
    if (need > limit) return 0;
    size_t cap = v->cap > limit / 2 ? limit : v->cap * 2;
    if (cap < need) cap = need;
    void *ptr = realloc(v->data == &empty_storage ? NULL : v->data, cap * stride);
    if (!ptr) return 0;
    v->data = ptr;
    v->cap = cap;
    return 1;
}

int tep_rt_buffer(TepBuffer *v, size_t cap, size_t stride) {
    *v = (TepBuffer){&empty_storage, 0, 0};
    return grow(v, cap, stride);
}

int tep_rt_reserve(TepBuffer *v, size_t extra, size_t stride) {
    return grow(v, extra, stride);
}

void tep_rt_free(void *data) {
    if (data != &empty_storage) free(data);
}

void *tep_rt_box(const void *item, size_t stride) {
    if (!stride) return &empty_storage;
    void *data = malloc(stride);
    if (data) memcpy(data, item, stride);
    return data;
}

// Source must not alias v. Only byte copies of initialized elements are made.
// On failure retain both the buffer and the caller's item(s) unmodified.
int tep_rt_append(TepBuffer *v, const void *src, size_t count, size_t stride) {
    if (!grow(v, count, stride)) return 0;
    if (stride && count) memcpy(v->data + v->len * stride, src, count * stride);
    v->len += count;
    return 1;
}

// The compiler checks index <= len and passes an independent item slot.
int tep_rt_insert(TepBuffer *v, size_t index, const void *item, size_t stride) {
    if (index > v->len || !grow(v, 1, stride)) return 0;
    if (stride) {
        unsigned char *slot = v->data + index * stride;
        if (index < v->len) memmove(slot + stride, slot, (v->len - index) * stride);
        memcpy(slot, item, stride);
    }
    ++v->len;
    return 1;
}

int tep_rt_remove(TepBuffer *v, size_t index, size_t stride, void *out, unsigned swap) {
    if (index >= v->len) return 0;
    --v->len;
    if (stride) {
        unsigned char *slot = v->data + index * stride;
        memcpy(out, slot, stride);
        if (index != v->len) {
            if (swap) memcpy(slot, v->data + v->len * stride, stride);
            else memmove(slot, slot + stride, (v->len - index) * stride);
        }
    }
    return 1;
}

int tep_rt_push_char(TepBuffer *v, uint32_t scalar) {
    char bytes[4];
    size_t count = encode(bytes, scalar);
    return tep_rt_append(v, bytes, count, 1);
}

void tep_rt_fmt_text(TepBuffer *v, const void *text, size_t len) {
    if (!tep_rt_append(v, text, len, 1)) tep_rt_panic("format", "allocation failed", 17);
}

void tep_rt_fmt_int(TepBuffer *v, uint64_t low, uint64_t high, unsigned negative) {
    // A negative i128 can have a 20-digit magnitude even with a zero high word.
    // Near capacity, compute the exact length before growing as usual.
    if (v->cap - v->len >= (high ? 40u : 20u + !!negative)) {
        size_t n = tep_rt_decimal((char *)v->data + v->len, low, high, negative);
        v->len += n;
        return;
    }
    char buf[40];
    size_t n = tep_rt_decimal(buf, low, high, negative);
    tep_rt_fmt_text(v, buf, n);
}

void tep_rt_fmt_char(TepBuffer *v, uint32_t scalar) {
    if (!tep_rt_push_char(v, scalar)) tep_rt_panic("format", "allocation failed", 17);
}

#ifndef TEP_BROWSER
void tep_rt_fmt_float(TepBuffer *v, double x, unsigned single) {
    char buf[64];
    int n = general_float(buf, x, single);
    if (n < 0 || (size_t)n >= sizeof buf) tep_rt_panic("format", "format failed", 13);
    tep_rt_fmt_text(v, buf, (size_t)n);
}
#endif

// Keep the entire signed magnitude, including i128.MIN, in two portable words.
void tep_rt_fmt_radix(TepBuffer *v, uint64_t low, uint64_t high, unsigned negative, unsigned mode) {
    const char *digits = mode == 'X' ? "0123456789ABCDEF" : "0123456789abcdef";
    unsigned shift = mode == 'b' ? 1 : mode == 'o' ? 3 : 4;
    char buf[129];
    size_t pos = sizeof buf;
    do {
        buf[--pos] = digits[low & ((1u << shift) - 1)];
        low = (low >> shift) | (high << (64 - shift));
        high >>= shift;
    } while (low || high);
    if (negative) buf[--pos] = '-';
    tep_rt_fmt_text(v, buf + pos, sizeof buf - pos);
}

// Width counts Unicode scalar values. Only move bytes within the newly appended field.
void tep_rt_fmt_pad(TepBuffer *v, size_t start, unsigned width, unsigned align) {
    if (start > v->len) tep_rt_panic("format", "invalid field", 13);
    for (size_t i = start; i < v->len && width; ++i)
        if ((v->data[i] & 0xc0) != 0x80) --width;
    if (!width) return;
    if (!grow(v, width, 1)) tep_rt_panic("format", "allocation failed", 17);
    size_t left = align == '<' ? 0 : align == '^' ? width / 2 : width;
    if (align == '0' && start < v->len && v->data[start] == '-') ++start;
    memmove(v->data + start + left, v->data + start, v->len - start);
    memset(v->data + start, align == '0' ? '0' : ' ', left);
    memset(v->data + v->len + left, ' ', width - left);
    v->len += width;
}

#ifndef TEP_BROWSER
void tep_rt_fmt_fixed(TepBuffer *v, double x, unsigned precision) {
    char buf[336]; // sign + 309 integral digits + point + at most 18 decimals + NUL
    if (x != x) { tep_rt_fmt_text(v, "nan", 3); return; }
    if (precision > 18) tep_rt_panic("format", "invalid precision", 17);
    int n = snprintf(buf, sizeof buf, "%.*f", (int)precision, x);
    if (n < 0 || (size_t)n >= sizeof buf) tep_rt_panic("format", "format failed", 13);
    tep_rt_fmt_text(v, buf, (size_t)n);
}
#endif

#ifndef TEP_BROWSER
#include "sort.inc"
#endif
