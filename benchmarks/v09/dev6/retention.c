// Single-process checkpoints. Never read RSS from an allocation-instrumented image.
#ifdef CENSUS
#define KERNEL systems
#define main original_heap_main
#include "../dev5/heap.c"
#undef main
#else
#define _GNU_SOURCE
#include <dirent.h>
#include <malloc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
extern uint64_t systems(uint64_t, uint64_t, uint64_t);
void observe(const uint8_t *p, size_t n) {
    __asm__ volatile("" : : "r"(p), "r"(n) : "memory");
}

static size_t count_dir(const char *path) {
    DIR *d = opendir(path);
    if (!d) abort();
    size_t n = 0;
    while (readdir(d)) ++n;
    if (closedir(d) != 0 || n < 2) abort();
    return n - 2;
}

static size_t rss_kib(void) {
    FILE *in = fopen("/proc/self/smaps_rollup", "r");
    if (!in) abort();
    char buf[1024];
    size_t rss = 0;
    while (fgets(buf, sizeof buf, in))
        if (sscanf(buf, "Rss: %zu kB", &rss) == 1) break;
    if (fclose(in) != 0 || !rss) abort();
    return rss;
}
#endif

int main(int argc, char **argv) {
    if (argc != 6) return 2;
    size_t id = strtoull(argv[1], NULL, 10), n = strtoull(argv[2], NULL, 10);
    size_t seed = strtoull(argv[3], NULL, 10), want = strtoull(argv[4], NULL, 10);
    size_t rounds = strtoull(argv[5], NULL, 10);
    for (size_t i = 0; i <= rounds; i++) {
        if (i && systems(id, n, seed) != want) return 3;
        if ((i & (i - 1)) && i != rounds) continue;
#ifdef CENSUS
        pthread_mutex_lock(&lock);
        printf("%zu %zu %zu %zu %zu %zu %zu\n", i, calls, requested, peak, live, used, unknown);
        pthread_mutex_unlock(&lock);
#else
        size_t rss = rss_kib(), threads = count_dir("/proc/self/task");
        size_t fds = count_dir("/proc/self/fd") - 1;
        struct mallinfo2 m = mallinfo2();
        printf("%zu %zu %zu %zu %zu %zu %zu\n",
               i, rss, threads, fds, m.arena, m.uordblks, m.hblkhd);
#endif
    }
    return 0;
}
