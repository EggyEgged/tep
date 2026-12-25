#include <assert.h>
#include <ctype.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static size_t mix_hash(size_t raw) {
    size_t z = raw + UINT64_C(11400714819323198485);
    z = (z ^ (z >> 30)) * UINT64_C(13787848793156543929);
    z = (z ^ (z >> 27)) * UINT64_C(10723151780598845931);
    return z ^ (z >> 31);
}

typedef struct {
    bool occupied;
    size_t hash;
    size_t key;
    size_t value;
} MapSlot;

typedef struct {
    MapSlot *slots;
    size_t cap;
    size_t size;
} CMap;

static void cmap_grow(CMap *m, size_t new_cap) {
    MapSlot *next = calloc(new_cap, sizeof(MapSlot));
    assert(next);
    for (size_t i = 0; i < m->cap; ++i) {
        if (!m->slots[i].occupied) continue;
        size_t idx = m->slots[i].hash & (new_cap - 1);
        while (next[idx].occupied) idx = (idx + 1) & (new_cap - 1);
        next[idx] = m->slots[i];
    }
    free(m->slots);
    m->slots = next;
    m->cap = new_cap;
}

static void cmap_insert(CMap *m, size_t key, size_t value) {
    if (m->cap == 0) {
        cmap_grow(m, 8);
    } else if (m->size + 1 > m->cap - m->cap / 4) {
        cmap_grow(m, m->cap * 2);
    }
    size_t h = mix_hash(key);
    size_t idx = h & (m->cap - 1);
    while (m->slots[idx].occupied) {
        if (m->slots[idx].hash == h && m->slots[idx].key == key) {
            m->slots[idx].value = value;
            return;
        }
        idx = (idx + 1) & (m->cap - 1);
    }
    m->slots[idx] = (MapSlot){true, h, key, value};
    m->size += 1;
}

static bool cmap_get(const CMap *m, size_t key, size_t *out) {
    if (m->cap == 0) return false;
    size_t h = mix_hash(key);
    size_t idx = h & (m->cap - 1);
    while (m->slots[idx].occupied) {
        if (m->slots[idx].hash == h && m->slots[idx].key == key) {
            *out = m->slots[idx].value;
            return true;
        }
        idx = (idx + 1) & (m->cap - 1);
    }
    return false;
}

static bool cmap_remove(CMap *m, size_t key, size_t *out) {
    if (m->cap == 0) return false;
    size_t h = mix_hash(key);
    size_t mask = m->cap - 1;
    size_t idx = h & mask;
    while (m->slots[idx].occupied) {
        if (m->slots[idx].hash == h && m->slots[idx].key == key) {
            *out = m->slots[idx].value;
            m->slots[idx].occupied = false;
            m->size -= 1;
            /* Backward-shift deletion matching tep's flat open-addressing HashMap. */
            size_t hole = idx;
            size_t cur = (hole + 1) & mask;
            while (m->slots[cur].occupied) {
                size_t home = m->slots[cur].hash & mask;
                size_t dist_cur = (cur - home) & mask;
                size_t dist_hole = (cur - hole) & mask;
                if (dist_cur >= dist_hole) {
                    m->slots[hole] = m->slots[cur];
                    m->slots[cur].occupied = false;
                    hole = cur;
                }
                cur = (cur + 1) & mask;
            }
            return true;
        }
        idx = (idx + 1) & mask;
    }
    return false;
}

static int cmp_usize(const void *a, const void *b) {
    size_t x = *(const size_t *)a;
    size_t y = *(const size_t *)b;
    return (x > y) - (x < y);
}

static bool binary_search_usize(const size_t *data, size_t len, size_t key) {
    size_t lo = 0, hi = len;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        if (data[mid] < key) {
            lo = mid + 1;
        } else if (data[mid] > key) {
            hi = mid;
        } else {
            return true;
        }
    }
    return false;
}

typedef struct {
    size_t value;
} Item;

typedef struct {
    char *name;
    char *value;
} Header;

typedef struct {
    char *method;
    char *target;
    char *path;
    char *query;
    char *version;
    Header *headers;
    size_t header_len;
    size_t header_cap;
} Request;

static char *dup_range(const char *s, size_t len) {
    char *out = malloc(len + 1);
    assert(out);
    memcpy(out, s, len);
    out[len] = '\0';
    return out;
}

static char *dup_lower(const char *s, size_t len) {
    char *out = malloc(len + 1);
    assert(out);
    for (size_t i = 0; i < len; ++i) {
        out[i] = (char)tolower((unsigned char)s[i]);
    }
    out[len] = '\0';
    return out;
}

static void request_free(Request *r) {
    free(r->method);
    free(r->target);
    free(r->path);
    free(r->query);
    free(r->version);
    for (size_t i = 0; i < r->header_len; ++i) {
        free(r->headers[i].name);
        free(r->headers[i].value);
    }
    free(r->headers);
}

static const char *request_header(const Request *r, const char *name) {
    for (size_t i = 0; i < r->header_len; ++i) {
        if (strcmp(r->headers[i].name, name) == 0) {
            return r->headers[i].value;
        }
    }
    return NULL;
}

static bool parse_request_owned(const char *raw, size_t raw_len, Request *out) {
    char *owned = dup_range(raw, raw_len);
    if (raw_len < 4 || memcmp(owned + raw_len - 4, "\r\n\r\n", 4) != 0) {
        free(owned);
        return false;
    }
    size_t trimmed_len = raw_len - 4;
    if (memchr(owned, '\0', trimmed_len) != NULL) {
        free(owned);
        return false;
    }
    const char *line_end = strstr(owned, "\r\n");
    size_t line_len = line_end ? (size_t)(line_end - owned) : trimmed_len;
    const char *sp1 = memchr(owned, ' ', line_len);
    if (!sp1) {
        free(owned);
        return false;
    }
    size_t mlen = (size_t)(sp1 - owned);
    const char *sp2 = memchr(sp1 + 1, ' ', line_len - mlen - 1);
    if (!sp2) {
        free(owned);
        return false;
    }
    size_t tlen = (size_t)(sp2 - (sp1 + 1));
    size_t vlen = line_len - mlen - 1 - tlen - 1;
    if (tlen == 0 || sp1[1] != '/' || vlen != 8 || memcmp(sp2 + 1, "HTTP/1.1", 8) != 0) {
        free(owned);
        return false;
    }
    const char *q = memchr(sp1 + 1, '?', tlen);
    size_t plen = q ? (size_t)(q - (sp1 + 1)) : tlen;
    size_t qlen = q ? tlen - plen - 1 : 0;

    out->method = dup_range(owned, mlen);
    out->target = dup_range(sp1 + 1, tlen);
    out->path = dup_range(sp1 + 1, plen);
    out->query = q ? dup_range(q + 1, qlen) : dup_range("", 0);
    out->version = dup_range(sp2 + 1, vlen);
    out->headers = NULL;
    out->header_len = 0;
    out->header_cap = 0;

    if (line_end) {
        const char *p = line_end + 2;
        const char *end = owned + trimmed_len;
        while (p < end) {
            const char *eol = strstr(p, "\r\n");
            size_t hlen = eol ? (size_t)(eol - p) : (size_t)(end - p);
            const char *colon = memchr(p, ':', hlen);
            if (!colon || colon == p) {
                request_free(out);
                free(owned);
                return false;
            }
            size_t nlen = (size_t)(colon - p);
            const char *val = colon + 1;
            const char *vend = p + hlen;
            while (val < vend && (*val == ' ' || *val == '\t')) val++;
            while (vend > val && (vend[-1] == ' ' || vend[-1] == '\t')) vend--;
            if (out->header_len == out->header_cap) {
                size_t next_cap = out->header_cap ? out->header_cap * 2 : 4;
                Header *next = realloc(out->headers, next_cap * sizeof(Header));
                assert(next);
                out->headers = next;
                out->header_cap = next_cap;
            }
            out->headers[out->header_len].name = dup_lower(p, nlen);
            out->headers[out->header_len].value = dup_range(val, (size_t)(vend - val));
            out->header_len += 1;
            if (!eol) break;
            p = eol + 2;
        }
    }
    free(owned);
    return true;
}

size_t bench_work(size_t which, size_t n) {
    size_t total = 0;
    if (which == 0) {
        CMap map = {0};
        for (size_t i = 0; i < n; ++i) {
            cmap_insert(&map, i, i);
        }
        for (size_t i = 0; i < n; ++i) {
            size_t v = 0;
            bool ok = cmap_get(&map, i, &v);
            assert(ok);
            total += v;
        }
        size_t removed = 0;
        for (size_t i = 0; i < n; ++i) {
            size_t v = 0;
            bool ok = cmap_remove(&map, i, &v);
            assert(ok);
            removed += v;
        }
        assert(removed == total && map.size == 0);
        free(map.slots);
        return total;
    } else if (which == 1) {
        size_t cap = 0, len = 0;
        size_t *values = NULL;
        uint64_t state = UINT64_C(123456789);
        for (size_t i = 0; i < n; ++i) {
            state = state * UINT64_C(6364136223846793005) + UINT64_C(1442695040888963407);
            if (len == cap) {
                cap = cap ? cap * 2 : 8;
                size_t *next = realloc(values, cap * sizeof(size_t));
                assert(next);
                values = next;
            }
            values[len++] = (size_t)((state >> 33) % 2048);
        }
        qsort(values, len, sizeof(size_t), cmp_usize);
        size_t hits = 0;
        for (size_t i = 0; i < n; ++i) {
            if (binary_search_usize(values, len, i % 2048)) hits += 1;
        }
        size_t write = 0;
        for (size_t i = 0; i < len; ++i) {
            if (write == 0 || values[i] != values[write - 1]) {
                values[write++] = values[i];
            }
        }
        len = write;
        free(values);
        return hits * 100000 + len;
    } else if (which == 2) {
        Item *values = malloc(n * sizeof(Item));
        assert(values);
        for (size_t i = 0; i < n; ++i) {
            values[i].value = i;
        }
        for (size_t i = 0; i < n; ++i) {
            total += values[i].value;
        }
        free(values);
        return total;
    } else if (which == 3) {
        size_t taken = 0;
        for (size_t x = 0; x < n && taken < 4096; ++x) {
            if (x % 2 == 0) {
                total += x * 3 + 1;
                taken += 1;
            }
        }
        return total;
    } else {
        static const char raw[] =
            "GET /tasks?status=open&limit=20 HTTP/1.1\r\n"
            "Host: 127.0.0.1:8080\r\n"
            "User-Agent: bench/1.0\r\n"
            "Accept: application/json\r\n"
            "Connection: close\r\n\r\n";
        size_t raw_len = sizeof(raw) - 1;
        for (size_t i = 0; i < n; ++i) {
            Request req;
            bool ok = parse_request_owned(raw, raw_len, &req);
            assert(ok);
            total += strlen(req.target);
            const char *host = request_header(&req, "host");
            const char *conn = request_header(&req, "connection");
            assert(host && conn);
            total += strlen(host);
            total += strlen(conn);
            request_free(&req);
        }
        return total;
    }
}
