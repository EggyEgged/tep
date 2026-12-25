// Owned buffer helpers. The compiler supplies alignment <= max_align_t, valid
// element storage and the exact stride. No element destructor is called here.
typedef struct {
    unsigned char *data;
    size_t len;
    size_t cap;
} TepBuffer;

static _Alignas(max_align_t) unsigned char empty_storage;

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
    char buf[40];
    size_t n = decimal(buf, low, high, negative);
    tep_rt_fmt_text(v, buf, n);
}

void tep_rt_fmt_char(TepBuffer *v, uint32_t scalar) {
    if (!tep_rt_push_char(v, scalar)) tep_rt_panic("format", "allocation failed", 17);
}

void tep_rt_fmt_float(TepBuffer *v, double x, unsigned single) {
    char buf[64];
    int n = snprintf(buf, sizeof buf, single ? "%.9g" : "%.17g", x);
    if (n < 0 || (size_t)n >= sizeof buf) tep_rt_panic("format", "format failed", 13);
    tep_rt_fmt_text(v, buf, (size_t)n);
}

// Explicit hosted storage has a separate allocation domain from Vec and Box.
// Store the release callback alongside each block so changing defaults cannot
// mismatch the allocator. Never invoke user code while holding the registry lock.
#include <pthread.h>
typedef void *(*TepAllocate)(size_t, size_t);
typedef int32_t (*TepRelease)(void *);
typedef struct TepStorage {
    void *base;
    size_t extent;
    TepRelease release;
    struct TepStorage *next;
} TepStorage;
static pthread_mutex_t tep_storage_mu = PTHREAD_MUTEX_INITIALIZER;
static TepStorage *tep_storage;
static TepAllocate tep_default_allocate;
static TepRelease tep_default_release;

void tep_rt_set_allocator(TepAllocate allocate, TepRelease release) {
    pthread_mutex_lock(&tep_storage_mu);
    tep_default_allocate = allocate;
    tep_default_release = release;
    pthread_mutex_unlock(&tep_storage_mu);
}

void *tep_rt_allocate_in(size_t size, size_t align, TepAllocate allocate, TepRelease release) {
    if (!size || size > PTRDIFF_MAX || !align || align > PTRDIFF_MAX ||
        (align & (align - 1))) return NULL;
    TepStorage *block = malloc(sizeof(*block));
    if (!block) return NULL;
    void *base = NULL;
    if (allocate) {
        base = allocate(size, align);
    } else if (posix_memalign(&base, align < sizeof(void *) ? sizeof(void *) : align, size)) {
        base = NULL;
    }
    if (!base) {
        free(block);
        return NULL;
    }
    if ((uintptr_t)base % align)
        tep_rt_panic("allocator", "misaligned block", sizeof("misaligned block") - 1);
    pthread_mutex_lock(&tep_storage_mu);
    *block = (TepStorage){base, size, release, tep_storage};
    tep_storage = block;
    pthread_mutex_unlock(&tep_storage_mu);
    return base;
}

void *tep_rt_aligned_alloc(size_t size, size_t align) {
    pthread_mutex_lock(&tep_storage_mu);
    TepAllocate allocate = tep_default_allocate;
    TepRelease release = tep_default_release;
    pthread_mutex_unlock(&tep_storage_mu);
    return tep_rt_allocate_in(size, align, allocate, release);
}

size_t tep_rt_remaining(const void *address) {
    size_t length = 0;
    uintptr_t p = (uintptr_t)address;
    pthread_mutex_lock(&tep_storage_mu);
    for (TepStorage *b = tep_storage; b; b = b->next) {
        uintptr_t start = (uintptr_t)b->base;
        if (p >= start && p - start < b->extent) {
            length = b->extent - (p - start);
            break;
        }
    }
    pthread_mutex_unlock(&tep_storage_mu);
    return length;
}

void tep_rt_aligned_free(void *base) {
    if (!base) return;
    pthread_mutex_lock(&tep_storage_mu);
    TepStorage **link = &tep_storage;
    while (*link && (*link)->base != base) link = &(*link)->next;
    TepStorage *block = *link;
    if (block) *link = block->next;
    pthread_mutex_unlock(&tep_storage_mu);
    if (!block)
        tep_rt_panic("deallocate", "unknown allocation base", sizeof("unknown allocation base") - 1);
    TepRelease release = block->release;
    free(block);
    if (!release) free(base);
    else if (release(base))
        tep_rt_panic("deallocate", "allocator release failed", sizeof("allocator release failed") - 1);
}
