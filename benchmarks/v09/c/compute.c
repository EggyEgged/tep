// Domain and workload IDs live in harness/compute.py. All sizes and sums
// fit within uint64_t on that domain, except explicitly modular recurrences.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef uint64_t word;
typedef uint32_t lanes4 __attribute__((vector_size(16)));
extern void observe(const uint8_t *data, size_t length);

static void *allocate(size_t count, size_t width) {
    if (count == 0) return NULL;
    if (count > SIZE_MAX / width) abort();
    void *p = malloc(count * width);
    if (!p) abort();
    return p;
}

static word bits(double x) {
    word result;
    memcpy(&result, &x, sizeof result);
    return result;
}

static word sample(word i, word seed) {
    return ((i * 1103515245 + seed * 12345) >> 11) & 65535;
}

static double *doubles(word n, word seed) {
    double *a = allocate(n, sizeof *a);
    for (word i = 0; i < n; i++) a[i] = (double)sample(i, seed);
    return a;
}

static word vectors(word which, word n, word seed) {
    double *a = doubles(n, seed);
    double *b = doubles(n, seed + 1);
    double total = 0;
    if (which == 2) {
        for (word i = 0; i < n; i++) a[i] += b[i];
        if (n) observe((const uint8_t *)a, n * sizeof *a);
        for (word i = 0; i < n; i++) total += a[i];
    } else {
        for (word i = 0; i < n; i++) total += a[i] * b[i];
    }
    free(b);
    free(a);
    return bits(total);
}

static word matrix(word n, word seed, int transpose) {
    double *a = doubles(n * n, seed);
    double *b = doubles(n * n, seed + 1);
    if (transpose) {
        for (word i = 0; i < n; i++) {
            for (word j = 0; j < i; j++) {
                double t = b[i * n + j];
                b[i * n + j] = b[j * n + i];
                b[j * n + i] = t;
            }
        }
    }
    double total = 0;
    for (word i = 0; i < n; i++) {
        for (word j = 0; j < n; j++) {
            double cell = 0;
            if (transpose) {
                for (word k = 0; k < n; k++) cell += a[i * n + k] * b[j * n + k];
            } else {
                for (word k = 0; k < n; k++) cell += a[i * n + k] * b[k * n + j];
            }
            total += cell;
        }
    }
    free(b);
    free(a);
    return bits(total);
}

static word escape(double cx, double cy) {
    double x = 0, y = 0;
    for (word i = 0; i < 48; i++) {
        double xx = x * x, yy = y * y;
        if (xx + yy > 4) return i;
        y = 2 * x * y + cy;
        x = xx - yy + cx;
    }
    return 48;
}

static word numeric(word which, word n, word seed) {
    switch (which) {
    case 0: {
        word x = seed;
        for (word i = 0; i < n; i++) {
            x = x * 6364136223846793005ULL + 1442695040888963407ULL;
            x ^= x >> 27;
        }
        return x;
    }
    case 1: {
        double x = (double)seed / 65536;
        for (word i = 0; i < n; i++) x = 3.875 * x * (1 - x);
        return bits(x);
    }
    case 2:
    case 3: return vectors(which, n, seed);
    case 4:
    case 32: return matrix(n, seed, which == 32);
    case 5: {
        word sum = 0;
        for (word i = 0; i < n; i++) sum += sample(i, seed);
        return sum;
    }
    case 6: {
        if (!n) return 0;
        double dx = (1 + (double)seed / 65536) / (double)n, area = 0;
        for (word i = 0; i < n; i++) {
            double x = ((double)i + 0.5) * dx;
            area += 4 / (1 + x * x);
        }
        return bits(area * dx);
    }
    case 7: {
        double total = 0;
        for (word i = 0; i < n; i++) {
            double x = (double)sample(i, seed) / 65536;
            total += (((x - 2) * x + 3) * x - 4) * x + 5;
        }
        return bits(total);
    }
    case 8: {
        word hits = 0;
        for (word j = 0; j < n; j++) {
            double y = (double)j * 2.5 / (double)n - 1.25;
            for (word i = 0; i < n; i++) {
                double x = ((double)i + (double)seed / 65536) * 3 / (double)n - 2;
                hits += escape(x, y);
            }
        }
        return hits;
    }
    case 9: {
        double position = (double)seed / 65536, velocity = 0;
        for (word i = 0; i < n; i++) {
            velocity -= position * 0.001;
            position += velocity * 0.001;
        }
        return bits(position) ^ bits(velocity);
    }
    default: {
        lanes4 v = {(uint32_t)seed, 13, 31, 47};
        for (word i = 0; i < n; i++) {
            v = v * v + __builtin_shufflevector(v, v, 1, 2, 3, 0);
        }
        return v[0] + v[1] + v[2] + v[3];
    }
    }
}

static word *words(word n, word seed) {
    word *a = allocate(n, sizeof *a);
    for (word i = 0; i < n; i++) a[i] = sample(i, seed);
    return a;
}

static word weighted(const word *a, word n) {
    word sum = 0;
    for (word i = 0; i < n; i++) sum += (i + 1) * a[i];
    return sum;
}

static void swap(word *a, word *b) {
    word t = *a;
    *a = *b;
    *b = t;
}

static void sift(word *a, word root, word stop) {
    while (2 * root + 1 < stop) {
        word child = 2 * root + 1;
        if (child + 1 < stop && a[child] < a[child + 1]) child++;
        if (a[root] >= a[child]) return;
        swap(&a[root], &a[child]);
        root = child;
    }
}

static word heapsort(word n, word seed) {
    word *a = words(n, seed);
    for (word i = n / 2; i; i--) sift(a, i - 1, n);
    for (word end = n; end > 1; end--) {
        swap(&a[0], &a[end - 1]);
        sift(a, 0, end - 1);
    }
    word result = weighted(a, n);
    free(a);
    return result;
}

static word search(word which, word n, word seed) {
    word *a = allocate(n, sizeof *a);
    for (word i = 0; i < n; i++) a[i] = 2 * i;
    word hits = 0;
    for (word q = 0; q < 64; q++) {
        word key = sample(q, seed) % (2 * n + 1);
        if (which == 31) key |= 1;
        if (which == 12) {
            word lo = 0, hi = n;
            while (lo < hi) {
                word mid = lo + (hi - lo) / 2;
                if (a[mid] < key) lo = mid + 1;
                else hi = mid;
            }
            if (lo < n && a[lo] == key) hits += lo + 1;
        } else {
            for (word i = 0; i < n; i++) {
                if (a[i] == key) {
                    hits += i + 1;
                    break;
                }
            }
        }
    }
    free(a);
    return hits;
}

static word bfs(word n, word seed) {
    if (!n) return 0;
    word *dist = allocate(n, sizeof *dist);
    word *queue = allocate(n, sizeof *queue);
    for (word i = 0; i < n; i++) dist[i] = n;
    word tail = 1;
    queue[0] = dist[0] = 0;
    for (word head = 0; head < tail; head++) {
        word u = queue[head];
        word neighbors[2] = {(u + 1) % n, sample(u, seed) % n};
        for (word j = 0; j < 2; j++) {
            word v = neighbors[j];
            if (dist[v] == n) {
                dist[v] = dist[u] + 1;
                queue[tail++] = v;
            }
        }
    }
    word result = weighted(dist, n);
    free(queue);
    free(dist);
    return result;
}

static word shortest(word n, word seed) {
    word *d = allocate(n + 1, sizeof *d);
    d[0] = 0;
    for (word i = 1; i <= n; i++) {
        word best = d[i - 1] + 1 + sample(i, seed) % 11;
        if (i >= 5) {
            word other = d[i - 5] + 1 + sample(i, seed + 1) % 23;
            if (other < best) best = other;
        }
        d[i] = best;
    }
    word result = d[n];
    free(d);
    return result;
}

static word visit(const word *a, word n, word i, word depth) {
    if (i >= n) return 0;
    return a[i] * depth + visit(a, n, i * 2 + 1, depth + 1)
                        + visit(a, n, i * 2 + 2, depth + 1);
}

static uint8_t *text(word n, word seed) {
    uint8_t *a = allocate(n, 1);
    for (word i = 0; i < n; i++) a[i] = 97 + sample(i * i, seed) % 4;
    return a;
}

static word count_matches(word n, word seed) {
    uint8_t *a = text(n, seed);
    word total = 0;
    for (word i = 0; i + 4 <= n; i++) {
        if (a[i] == 97 && a[i+1] == 98 && a[i+2] == 99 && a[i+3] == 100) total++;
    }
    free(a);
    return total;
}

static word edit_distance(word n, word seed) {
    uint8_t *a = text(n, seed), *b = text(n, seed + 113);
    word *row = allocate(n + 1, sizeof *row);
    for (word i = 0; i <= n; i++) row[i] = i;
    for (word i = 1; i <= n; i++) {
        word prev = row[0];
        row[0] = i;
        for (word j = 1; j <= n; j++) {
            word old = row[j], cost = prev + (a[i - 1] != b[j - 1]);
            if (old + 1 < cost) cost = old + 1;
            if (row[j - 1] + 1 < cost) cost = row[j - 1] + 1;
            row[j] = cost;
            prev = old;
        }
    }
    word result = row[n];
    free(row);
    free(b);
    free(a);
    return result;
}

static word filtering(word n, word seed) {
    word *a = words(n, seed);
    word size = 0;
    for (word i = 0; i < n; i++) {
        if (a[i] < 32768) a[size++] = a[i];
    }
    word result = weighted(a, size);
    free(a);
    return result;
}

static uint8_t *block(word capacity, word value) {
    uint8_t *p = allocate(capacity, 1);
    p[0] = (uint8_t)value;
    observe(p, 1);
    return p;
}

static word allocations(word n, word seed, word capacity) {
    word sum = 0;
    for (word i = 0; i < n; i++) {
        uint8_t *p = block(capacity, sample(i, seed));
        sum += p[0];
        free(p);
    }
    return sum;
}

static word growing(word n, word seed) {
    uint8_t *a = NULL;
    word capacity = 0, total = 0;
    for (word i = 0; i < n; i++) {
        if (i == capacity) {
            capacity = capacity ? capacity * 2 : 8;
            a = realloc(a, capacity);
            if (!a) abort();
        }
        a[i] = (uint8_t)sample(i, seed);
    }
    if (n) observe(a, n);
    for (word i = 0; i < n; i++) total += a[i];
    free(a);
    return total;
}

static word arena(word n, word seed) {
    uint8_t *a = allocate(n, 16);
    word cursor = 0, total = 0;
    for (word i = 0; i < n; i++) {
        // malloc and the 16-byte stride satisfy the requested 8-byte alignment.
        memset(a + cursor, 0, 16);
        a[cursor] = (uint8_t)sample(i, seed);
        cursor += 16;
    }
    for (word j = 0; j < cursor; j++) total += a[j];
    free(a);
    return total;
}

static word transfer(word n, word seed, int copying) {
    if (!n) return 0;
    uint8_t *out = allocate(n, 1), *src = NULL;
    word sum = 0;
    if (copying) {
        src = allocate(n, 1);
        memset(src, (uint8_t)seed, n);
        observe(src, n);
    }
    for (word i = 0; i < 8; i++) {
        if (copying) memcpy(out, src, n);
        else memset(out, (uint8_t)(seed + i), n);
        observe(out, n);
        sum += out[i % n];
    }
    free(src);
    free(out);
    return sum;
}

static word access_pattern(word which, word n, word seed) {
    if (!n) return 0;
    word *links = allocate(n, sizeof *links);
    for (word i = 0; i < n; i++) links[i] = i;
    word state = seed;
    for (word end = n - 1; end; end--) {
        state = state * 6364136223846793005ULL + 1442695040888963407ULL;
        swap(&links[end], &links[state % end]);
    }
    word sum = 0, p = seed % n;
    for (word scan = 0; scan < 16; scan++) {
        for (word i = 0; i < n; i++) {
            if (which == 26) p = links[i];
            else if (which == 27) p = links[links[i]];
            else p = links[p];
            sum += (scan * n + i + 1) * p;
        }
    }
    free(links);
    return sum;
}

static word histogram(word n, word seed) {
    uint8_t bins[256] = {0};
    for (word i = 0; i < n; i++) bins[sample(i, seed) & 255]++;
    observe(bins, sizeof bins);
    word total = 0;
    for (word j = 0; j < 256; j++) total += (j + 1) * bins[j];
    return total;
}

static word churn(word n, word seed) {
    uint8_t **blocks = allocate(n, sizeof *blocks);
    for (word i = 0; i < n; i++) {
        blocks[i] = block(32 + sample(i, seed) % 480, sample(i, seed));
    }
    for (word i = 0; i < n; i += 2) {
        uint8_t *next = block(512 + sample(i, seed) % 512, sample(i, seed + 1));
        free(blocks[i]);
        blocks[i] = next;
    }
    word sum = 0;
    for (word i = 0; i < n; i++) {
        sum += blocks[i][0];
        free(blocks[i]);
    }
    free(blocks);
    return sum;
}

word compute(word which, word n, word seed) {
    if (which <= 10 || which == 32) return numeric(which, n, seed);
    switch (which) {
    case 11: return heapsort(n, seed);
    case 12:
    case 13:
    case 31: return search(which, n, seed);
    case 14: return bfs(n, seed);
    case 15: return shortest(n, seed);
    case 16: {
        word *tree = words(n, seed);
        word result = visit(tree, n, 0, 1);
        free(tree);
        return result;
    }
    case 17: return count_matches(n, seed);
    case 18: return edit_distance(n, seed);
    case 19: return filtering(n, seed);
    case 20: return allocations(n, seed, 32);
    case 21: return allocations(n, seed, 262144);
    case 22: return growing(n, seed);
    case 23: return arena(n, seed);
    case 24:
    case 25: return transfer(n, seed, which == 24);
    case 26:
    case 27:
    case 28: return access_pattern(which, n, seed);
    case 29: return histogram(n, seed);
    case 30: return churn(n, seed);
    default: abort();
    }
}
