#define _GNU_SOURCE
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    double *values;
    size_t n;
} Data;
static int compare(const void *a, const void *b) {
    double x = *(const double *)a, y = *(const double *)b;
    return (x > y) - (x < y);
}
static void *sort(void *ctx) {
    Data *d = ctx;
    qsort(d->values, d->n, sizeof(double), compare);
    return NULL;
}

// Numeric TSV, one column. Sort a private copy while the main thread reduces.
int main(int argc, char **argv) {
    if (argc != 6 || strcmp(argv[1], "--workers") || strcmp(argv[2], "2") ||
        strcmp(argv[3], "--delimiter") || strcmp(argv[4], "tab"))
        return 2;
    FILE *f = fopen(argv[5], "r");
    if (!f) {
        perror("open");
        return 1;
    }
    size_t cap = 1024, n = 0, width = 0;
    double *values = malloc(sizeof(double) * cap);
    if (!values)
        abort();
    char *line = NULL;
    while (getline(&line, &width, f) >= 0) {
        char *end;
        double x = strtod(line, &end);
        if (line == end || !isfinite(x) || end[strspn(end, " \r\n")]) {
            fputs("invalid number\n", stderr);
            free(values);
            free(line);
            fclose(f);
            return 1;
        }
        if (n == cap) {
            cap *= 2;
            values = reallocarray(values, cap, sizeof(double));
            if (!values)
                abort();
        }
        values[n++] = x;
    }
    free(line);
    if (ferror(f) || !n) {
        fputs("input error\n", stderr);
        free(values);
        fclose(f);
        return 1;
    }
    fclose(f);
    double *sorted = malloc(sizeof(double) * n);
    if (!sorted)
        abort();
    memcpy(sorted, values, n * sizeof(double));
    Data job = {sorted, n};
    pthread_t worker;
    if (pthread_create(&worker, NULL, sort, &job))
        abort();
    double sum = 0, lo = values[0], hi = values[0], ss = 0;
    for (size_t i = 0; i < n; i++) {
        double x = values[i];
        sum += x;
        if (x < lo)
            lo = x;
        if (x > hi)
            hi = x;
    }
    double mean = sum / n;
    for (size_t i = 0; i < n; i++) {
        double d = values[i] - mean;
        ss += d * d;
    }
    if (pthread_join(worker, NULL))
        abort();
    double median = (sorted[n / 2] + sorted[(n - 1) / 2]) * 0.5;
    printf("count=%zu\nsum=%.17g\nmean=%.17g\nvariance=%.17g\nstddev=%.17g\nmin=%.17g\nmax=%."
           "17g\nmedian=%.17g\np95=%.17g\nworkers=2\n",
           n, sum, mean, ss / n, sqrt(ss / n), lo, hi, median, sorted[(95 * n + 99) / 100 - 1]);
    free(values);
    free(sorted);
    return fflush(stdout) != 0;
}
