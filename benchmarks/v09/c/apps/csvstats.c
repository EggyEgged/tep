#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    size_t n;
    double sum, lo, hi;
} Stats;
static int report(char *text) {
    GArray *cols = g_array_new(FALSE, TRUE, sizeof(Stats));
    size_t rows = 0, width = 0;
    while (*text) {
        size_t col = 0;
        for (;;) {
            char *field = text, *out = text;
            if (*text == '"') {
                ++text;
                for (;;) {
                    if (!*text)
                        goto invalid;
                    if (*text == '"') {
                        ++text;
                        if (*text != '"')
                            break;
                    }
                    *out++ = *text++;
                }
            } else {
                while (*text && !strchr(",\n\r", *text)) {
                    if (*text == '"')
                        goto invalid;
                    *out++ = *text++;
                }
            }
            char sep = *text;
            if (sep && !strchr(",\n\r", sep))
                goto invalid;
            if (sep)
                ++text;
            if (sep == '\r' && *text == '\n')
                ++text;
            *out = 0;
            if (!rows)
                g_array_set_size(cols, col + 1);
            if (col >= cols->len)
                goto invalid;
            Stats *s = &g_array_index(cols, Stats, col++);
            field = g_strstrip(field);
            char *end;
            double x = strtod(field, &end);
            if (end != field && !*end) {
                if (!s->n || x < s->lo)
                    s->lo = x;
                if (!s->n || x > s->hi)
                    s->hi = x;
                s->n++;
                s->sum += x;
            }
            if (sep != ',')
                break;
        }
        if (rows++ && width != col)
            goto invalid;
        width = col;
    }
    printf("%zu rows, %zu columns\n", rows, width);
    for (size_t i = 0; i < width; i++) {
        Stats s = g_array_index(cols, Stats, i);
        if (s.n)
            printf("column %zu: count=%zu sum=%.17g min=%.17g max=%.17g mean=%.17g\n", i + 1, s.n,
                   s.sum, s.lo, s.hi, s.sum / s.n);
    }
    g_array_free(cols, TRUE);
    return fflush(stdout) != 0;
invalid:
    g_array_free(cols, TRUE);
    fputs("malformed CSV\n", stderr);
    return 1;
}

int main(int argc, char **argv) {
    if (argc != 2)
        return 2;
    char *text;
    gsize size;
    if (!g_file_get_contents(argv[1], &text, &size, NULL)) {
        perror("read");
        return 1;
    }
    if (!g_utf8_validate(text, size, NULL)) {
        fputs("invalid UTF-8\n", stderr);
        g_free(text);
        return 1;
    }
    int status = report(text);
    g_free(text);
    return status;
}
