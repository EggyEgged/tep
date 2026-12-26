// Use the existing Linux heap tracker around exactly one full probe main.
// Link this adapter with --wrap=main only in the separate census build.
#define KERNEL sync_trial
#define main census
#include "../../dev4/heap.c"
#undef main
#undef KERNEL

int __real_main(int argc, char **argv);
static int saved_argc;
static char **saved_argv;

uint64_t sync_trial(uint64_t id, uint64_t n, uint64_t seed) {
    (void)id;
    (void)n;
    (void)seed;
    if (__real_main(saved_argc, saved_argv)) abort();
    return 0;
}

int __wrap_main(int argc, char **argv) {
    saved_argc = argc;
    saved_argv = argv;
    char *args[] = {"probe", "0", "0", "0", "0", "1", NULL};
    // The original C main falls through on success. When renamed, its
    // result must be ignored. sync_trial checks the actual process body.
    census(6, args);
    return 0;
}
