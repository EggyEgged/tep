#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <errno.h>
#include <math.h>
#include <search.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// These kernels have the bounded n and seed domain in harness/library.py.
// Failed allocations, invalid input and missing keys fail the whole trial.
static void require(bool ok) {
    if (!ok)
        abort();
}

static void *array(size_t n, size_t width) {
    if (!n)
        return NULL;
    void *p = malloc(n * width);
    require(p != NULL);
    return p;
}

static size_t sample(size_t i, size_t seed) {
    return (i + seed) * 48271 % 65521;
}

static size_t key(size_t i, size_t seed) {
    return (i * 2654435761u) ^ seed;
}

typedef struct {
    size_t *data, len, cap;
} Vector;

static void push(Vector *v, size_t x) {
    if (v->len == v->cap) {
        v->cap = v->cap ? v->cap * 2 : 8;
        v->data = realloc(v->data, v->cap * sizeof(size_t));
        require(v->data != NULL);
    }
    v->data[v->len++] = x;
}

static size_t sum(const size_t *data, size_t n) {
    size_t total = 0;
    for (size_t i = 0; i < n; ++i)
        total += data[i];
    return total;
}

static size_t consume(Vector v) {
    size_t total = sum(v.data, v.len);
    free(v.data);
    return total;
}

static size_t vector(size_t which, size_t n, size_t seed) {
    size_t cap = which ? n : 0;
    Vector v = {array(cap, sizeof(size_t)), 0, cap};
    for (size_t i = 0; i < n; ++i)
        push(&v, sample(i, seed));
    if (which == 2)
        return consume(v);
    size_t total = sum(v.data, v.len);
    free(v.data);
    return total;
}

// Linear probing, no resize because all inserts are known up front.
// Keys are unique. Removals follow all insertions so tombstones suffice.
static size_t hash(size_t raw) {
    size_t z = raw + UINT64_C(11400714819323198485);
    z = (z ^ (z >> 30)) * UINT64_C(13787848793156543929);
    z = (z ^ (z >> 27)) * UINT64_C(10723151780598845931);
    return z ^ (z >> 31);
}

enum { EMPTY, FULL, REMOVED };
typedef struct {
    size_t k, value;
    unsigned char state;
} Slot;

static Slot *probe(Slot *slots, size_t mask, size_t k) {
    size_t i = hash(k) & mask;
    while (slots[i].state != EMPTY && (slots[i].state != FULL || slots[i].k != k))
        i = (i + 1) & mask;
    return &slots[i];
}

static size_t table(size_t which, size_t n, size_t seed) {
    if (!n)
        return 0;
    size_t cap = 8;
    while (n > cap - cap / 4)
        cap *= 2;
    Slot *slots = calloc(cap, sizeof(Slot));
    require(slots != NULL);
    size_t size = 0;
    for (size_t i = 0; i < n; ++i) {
        size_t k = key(i, seed);
        Slot *s = probe(slots, cap - 1, k);
        size += s->state != FULL;
        *s = (Slot){k, which == 5 ? 0 : sample(i, seed), FULL};
    }
    size_t total = 0;
    size_t queries = which == 5 ? n * 2 : n;
    for (size_t i = 0; i < queries; ++i) {
        Slot *s = probe(slots, cap - 1, key(i, seed));
        if (which == 5) {
            total += s->state == FULL;
        } else {
            require(s->state == FULL);
            total += s->value;
            if (which == 4) {
                s->state = REMOVED;
                --size;
            }
        }
    }
    require(which != 4 || size == 0);
    free(slots);
    return total;
}

typedef struct {
    size_t k, value;
} Pair;

static int compare_pair(const void *a, const void *b) {
    size_t x = ((const Pair *)a)->k, y = ((const Pair *)b)->k;
    return (x > y) - (x < y);
}

static void keep_pair(void *entry) { (void)entry; }

static size_t tree(bool set, size_t n, size_t seed) {
    void *root = NULL;
    Pair *entries = array(n, sizeof(Pair));
    for (size_t i = 0; i < n; ++i) {
        entries[i] = (Pair){key(i, seed), set ? 0 : sample(i, seed)};
        require(tsearch(&entries[i], &root, compare_pair) != NULL);
    }
    size_t total = 0;
    for (size_t i = 0; i < (set ? n * 2 : n); ++i) {
        Pair needle = {key(i, seed), 0};
        void *const *hit = tfind(&needle, &root, compare_pair);
        if (set) {
            total += hit != NULL;
        } else {
            require(hit != NULL);
            total += ((const Pair *)*hit)->value;
        }
    }
    if (root)
        tdestroy(root, keep_pair);
    free(entries);
    return total;
}

static size_t deque(size_t n, size_t seed) {
    size_t cap = 1;
    while (cap < n)
        cap *= 2;
    size_t *q = array(cap, sizeof(size_t));
    size_t head = 0, tail = 0;
    for (size_t i = 0; i < n; ++i) {
        if (i % 2 == 0) {
            head = (head - 1) & (cap - 1);
            q[head] = sample(i, seed);
        } else {
            q[tail] = sample(i, seed);
            tail = (tail + 1) & (cap - 1);
        }
    }
    size_t total = 0;
    for (size_t i = 1; i <= n; ++i) {
        total += i * q[head];
        head = (head + 1) & (cap - 1);
    }
    free(q);
    return total;
}

static size_t heap(size_t n, size_t seed) {
    Vector v = {0};
    for (size_t i = 0; i < n; ++i) {
        size_t x = sample(i, seed), j = i;
        push(&v, x);
        while (j && v.data[(j - 1) / 2] < x) {
            v.data[j] = v.data[(j - 1) / 2];
            j = (j - 1) / 2;
        }
        v.data[j] = x;
    }
    size_t total = 0;
    for (size_t i = 1; i <= n; ++i) {
        total += i * v.data[0];
        size_t x = v.data[--v.len], j = 0;
        while (2 * j + 1 < v.len) {
            size_t child = 2 * j + 1;
            if (child + 1 < v.len && v.data[child + 1] > v.data[child])
                ++child;
            if (x >= v.data[child])
                break;
            v.data[j] = v.data[child];
            j = child;
        }
        v.data[j] = x;
    }
    free(v.data);
    return total;
}

static int compare_number(const void *a, const void *b) {
    size_t x = *(const size_t *)a, y = *(const size_t *)b;
    return (x > y) - (x < y);
}

static size_t distinct(size_t n, size_t seed) {
    size_t *v = array(n, sizeof(size_t));
    for (size_t i = 0; i < n; ++i)
        v[i] = sample(i, seed) % 503;
    if (n)
        qsort(v, n, sizeof(size_t), compare_number);
    size_t unique = 0;
    for (size_t i = 0; i < n; ++i)
        if (!unique || v[i] != v[unique - 1])
            v[unique++] = v[i];
    size_t total = 0;
    for (size_t i = 0; i < unique; ++i)
        total += (i + 1) * (v[i] + 1);
    free(v);
    return total;
}

static size_t mix(size_t x, size_t delta) {
    return (x ^ (x >> 14)) * 33 + delta;
}

static size_t first(size_t x) { return mix(x, 17); }
static size_t second(size_t x) { return mix(x, 31); }

typedef struct {
    size_t delta;
} Offset;

static size_t step(const Offset *op, size_t x) { return mix(x, op->delta); }
static size_t twice(const Offset *op, size_t x) { return mix(x, 2 * op->delta); }

typedef struct {
    const Offset *object;
    size_t (*apply)(const Offset *, size_t);
} Dynamic;

static size_t calls(size_t which, size_t n, size_t seed) {
    size_t x = seed;
    Offset op = {seed};
    if (which == 11) {
        for (size_t i = 0; i < n; ++i)
            x = first(x);
    } else if (which == 12) {
        size_t (*f)(size_t) = seed % 2 ? first : second;
        for (size_t i = 0; i < n; ++i)
            x = f(x);
    } else if (which == 14) {
        Dynamic d = {&op, seed % 2 ? step : twice};
        for (size_t i = 0; i < n; ++i)
            x = d.apply(d.object, x);
    } else {
        // Explicit environment for the closure and static specialization.
        for (size_t i = 0; i < n; ++i)
            x = step(&op, x);
    }
    return x;
}

typedef struct {
    enum { SINGLE, PAIR, SKIP } tag;
    size_t x, y;
} Event;

static Event event(size_t x) {
    if (x % 3 == 0)
        return (Event){SINGLE, x, 0};
    if (x % 3 == 1)
        return (Event){PAIR, x, x % 11};
    return (Event){SKIP, 0, 0};
}

typedef struct {
    bool ok;
    size_t value;
} Outcome;

static Outcome transform(size_t x) {
    Outcome valid = {x % 7 != 0, x};
    if (!valid.ok)
        return (Outcome){false, 3};
    return (Outcome){true, valid.value * 2};
}

static size_t owners(size_t n, size_t seed) {
    size_t **boxes = array(n, sizeof(*boxes));
    for (size_t i = 0; i < n; ++i) {
        boxes[i] = array(1, sizeof(size_t));
        *boxes[i] = sample(i, seed);
    }
    size_t total = 0;
    for (size_t i = 0; i < n; ++i) {
        total += *boxes[i];
        require(*boxes[i] < 65521);
        free(boxes[i]);
    }
    free(boxes);
    return total;
}

typedef struct {
    char *data;
    size_t len, cap;
} Text;

static void append(Text *s, const char *data, size_t len) {
    if (s->len + len + 1 > s->cap) {
        size_t cap = s->cap ? s->cap : 8;
        while (cap < s->len + len + 1)
            cap *= 2;
        s->data = realloc(s->data, cap);
        require(s->data != NULL);
        s->cap = cap;
    }
    memcpy(s->data + s->len, data, len);
    s->len += len;
    s->data[s->len] = 0;
}

static size_t checksum(const char *p, size_t n) {
    size_t total = 0;
    for (size_t i = 0; i < n; ++i)
        total += (i + 1) * (unsigned char)p[i];
    return total;
}

static size_t finish(Text s) {
    size_t total = checksum(s.data, s.len);
    free(s.data);
    return total;
}

static bool utf8(const unsigned char *p, size_t n) {
    for (size_t i = 0; i < n;) {
        unsigned c = p[i++];
        if (c < 0x80)
            continue;
        if (c < 0xc2 || c > 0xf4)
            return false;
        size_t extra = c < 0xe0 ? 1 : c < 0xf0 ? 2 : 3;
        if (n - i < extra)
            return false;
        unsigned next = p[i];
        if ((c == 0xe0 && next < 0xa0) || (c == 0xed && next >= 0xa0) ||
            (c == 0xf0 && next < 0x90) || (c == 0xf4 && next >= 0x90))
            return false;
        for (size_t j = 0; j < extra; ++j)
            if ((p[i++] & 0xc0) != 0x80)
                return false;
    }
    return true;
}

typedef struct {
    const char *ptr;
    size_t len;
} Slice;

static size_t text_work(size_t which, size_t n, size_t seed) {
    Text s = {0};
    if (which == 25) {
        s.cap = 7 * n + 1;
        s.data = array(s.cap, 1);
    }
    for (size_t i = 0; i < n; ++i) {
        if ((i + seed) % 2)
            append(&s, "xy🐍,", 7);
        else
            append(&s, "abλ,", 5);
    }
    if (which == 22) {
        append(&s, "::", 2);
        const char *p = strstr(s.data, "::");
        require(p != NULL);
        size_t index = p - s.data;
        free(s.data);
        return index;
    }
    if (which == 23) {
        Slice *parts = array(n + 1, sizeof(Slice));
        size_t count = 0;
        const char *start = s.data ? s.data : "", *p;
        while ((p = strchr(start, ','))) {
            require(count < n);
            parts[count++] = (Slice){start, (size_t)(p - start)};
            start = p + 1;
        }
        parts[count++] = (Slice){start, strlen(start)};
        size_t total = 0;
        for (size_t i = 0; i < count; ++i)
            total += (i + 1) * (parts[i].len + 1);
        free(parts);
        free(s.data);
        return total;
    }
    if (which == 24) {
        Text replaced = {0};
        const char *start = s.data ? s.data : "", *p;
        while ((p = strchr(start, ','))) {
            append(&replaced, start, p - start);
            append(&replaced, "||", 2);
            start = p + 1;
        }
        append(&replaced, start, strlen(start));
        free(s.data);
        return finish(replaced);
    }
    if (which == 25)
        require(utf8((const unsigned char *)s.data, s.len));
    return finish(s);
}

static const char *const ints[] = {"0", "852", "19", "12345", "78281", "99", "651", "96"};
static const char *const reals[] = {"0.125", "8.25e2", "19.5", "12345.0", "78.25", "99.5", "651.25", "96.75"};

static size_t integer(const char *s, char **end) {
    require(*s >= '0' && *s <= '9');
    errno = 0;
    size_t x = strtoul(s, end, 10);
    require(!errno);
    return x;
}

// Typed schema: a flat JSON array of unsigned integers. Read the padded
// representation into an owned vector and write a compact representation.
static size_t json_roundtrip(size_t n, size_t seed) {
    Text raw = {0}, packed = {0};
    append(&raw, "[", 1);
    for (size_t i = 0; i < n; ++i) {
        if (i)
            append(&raw, ", ", 2);
        const char *s = ints[sample(i, seed) % 8];
        append(&raw, s, strlen(s));
    }
    append(&raw, "]", 1);
    Vector v = {0};
    char *p = raw.data;
    require(*p++ == '[');
    p += strspn(p, " \n\t\r");
    if (*p != ']') {
        while (true) {
            char *start = p;
            size_t x = integer(start, &p);
            require(*start != '0' || p == start + 1);
            push(&v, x);
            p += strspn(p, " \n\t\r");
            if (*p == ']')
                break;
            require(*p++ == ',');
            p += strspn(p, " \n\t\r");
        }
    }
    require(*p == ']' && p[1] == 0);
    append(&packed, "[", 1);
    for (size_t i = 0; i < v.len; ++i) {
        char buf[32];
        if (i)
            append(&packed, ",", 1);
        int len = snprintf(buf, sizeof(buf), "%zu", v.data[i]);
        require(len > 0 && (size_t)len < sizeof(buf));
        append(&packed, buf, len);
    }
    append(&packed, "]", 1);
    free(raw.data);
    free(v.data);
    return finish(packed);
}

// The input domain is three columns, CRLF endings and no embedded newlines.
static size_t csv_roundtrip(size_t n, size_t seed) {
    Text raw = {0}, packed = {0};
    for (size_t i = 0; i < n; ++i) {
        const char *line = (i + seed) % 2 ? "α,\"a\"\"x\",9\r\n" : "a,\"b,b\",é\r\n";
        append(&raw, line, strlen(line));
    }
    typedef struct { Text fields[3]; } Row;
    Row *rows = n ? calloc(n, sizeof(Row)) : NULL;
    require(!n || rows != NULL);
    const char *p = raw.data ? raw.data : "";
    for (size_t i = 0; i < n; ++i) {
        for (size_t j = 0; j < 3; ++j) {
            Text *field = &rows[i].fields[j];
            if (*p == '"') {
                ++p;
                while (true) {
                    const char *q = strchr(p, '"');
                    require(q != NULL);
                    append(field, p, q - p);
                    p = q + 1;
                    if (*p != '"')
                        break;
                    append(field, p++, 1);
                }
            } else {
                size_t len = strcspn(p, ",\r\n\"");
                append(field, p, len);
                p += len;
            }
            require(*p++ == (j == 2 ? '\r' : ','));
        }
        require(*p++ == '\n');
    }
    require(!*p);
    for (size_t i = 0; i < n; ++i) {
        for (size_t j = 0; j < 3; ++j) {
            Text field = rows[i].fields[j];
            if (j)
                append(&packed, ",", 1);
            append(&packed, "\"", 1);
            for (size_t k = 0; k < field.len; ++k) {
                if (field.data[k] == '"')
                    append(&packed, "\"", 1);
                append(&packed, &field.data[k], 1);
            }
            append(&packed, "\"", 1);
            free(field.data);
        }
        append(&packed, "\r\n", 2);
    }
    free(rows);
    free(raw.data);
    return finish(packed);
}

uint64_t library(uint64_t which, uint64_t n, uint64_t seed) {
    size_t total = 0;
    switch (which) {
    case 0: case 1: case 2:
        return vector(which, n, seed);
    case 3: case 4: case 5:
        return table(which, n, seed);
    case 6: case 7:
        return tree(which == 7, n, seed);
    case 8: return deque(n, seed);
    case 9: return heap(n, seed);
    case 10: return distinct(n, seed);
    case 11: case 12: case 13: case 14: case 15:
        return calls(which, n, seed);
    case 16: case 17:
        for (size_t i = 0; i < n; ++i) {
            size_t x = sample(i, seed);
            if (x % 2 == 0)
                total += x * 3 + 1;
        }
        return total;
    case 18:
        for (size_t i = 0; i < n; ++i) {
            Event e = event(sample(i, seed));
            switch (e.tag) {
            case SINGLE: total += e.x; break;
            case PAIR: total += e.x * e.y; break;
            case SKIP: break;
            }
        }
        return total;
    case 19:
        for (size_t i = 0; i < n; ++i)
            total += transform(sample(i, seed)).value;
        return total;
    case 20: return owners(n, seed);
    case 21: case 22: case 23: case 24: case 25:
        return text_work(which, n, seed);
    case 26:
        for (size_t i = 0; i < n; ++i) {
            char buf[64];
            int len = snprintf(buf, sizeof(buf), "%zu:%zu;", i, (size_t)seed);
            require(len > 0 && (size_t)len < sizeof(buf));
            total += checksum(buf, len);
        }
        return total;
    case 27:
        for (size_t i = 0; i < n; ++i) {
            char *end;
            total += integer(ints[sample(i, seed) % 8], &end);
            require(!*end);
        }
        return total;
    case 28:
        for (size_t i = 0; i < n; ++i) {
            char *end;
            const char *token = reals[sample(i, seed) % 8];
            double x = strtod(token, &end);
            require(!*end && end != token && isfinite(x) && x >= 0 && x < 65536);
            total += (size_t)(x * 8.);
        }
        return total;
    case 29: return json_roundtrip(n, seed);
    case 30: return csv_roundtrip(n, seed);
    default: abort();
    }
}
