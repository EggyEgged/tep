// CLI for bench_compare.py. Keep stdout deterministic, including all joins.
#include <stdio.h>
#include <stdlib.h>
extern size_t scheduler(size_t spec, size_t n, size_t seed);
int main(int argc, char **argv) {
    if (argc != 4) return 2;
    size_t n = strtoull(argv[2], NULL, 10), seed = strtoull(argv[3], NULL, 10);
    printf("%zu\n", scheduler(strtoull(argv[1], NULL, 10), n, seed));
}
