// Use only in separately linked command-line programs. Wrapped allocations
// exclude internal calls in shared libraries, e.g. GLib and yyjson.
#define KERNEL run_program
#define main heap_probe
#include "../../dev5/heap.c"
#undef main
#undef KERNEL

int __real_main(int, char **);
static int saved_argc;
static char **saved_argv;

uint64_t run_program(uint64_t id, uint64_t n, uint64_t seed) {
    (void)id;
    (void)n;
    (void)seed;
    if (__real_main(saved_argc, saved_argv)) abort();
    return 0;
}

int __wrap_main(int argc, char **argv) {
    saved_argc = argc;
    saved_argv = argv;
    char *args[] = {"census", "0", "0", "0", "0", "1", NULL};
    heap_probe(6, args);
    return 0;
}
