// Linux/x86-64 fallback when perf is unavailable. Single-thread programs only.
// Record instruction pointers, never unwind or allocate in the signal handler.
#define _GNU_SOURCE
#include <link.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/time.h>
#include <ucontext.h>

static uintptr_t base, pc[65536];
static volatile sig_atomic_t used;

static int locate(struct dl_phdr_info *info, size_t size, void *arg) {
    (void)size;
    (void)arg;
    base = info->dlpi_addr;
    return 1;
}

static void sample(int sig, siginfo_t *info, void *ctx) {
    (void)sig;
    (void)info;
    ucontext_t *frame = ctx;
    if (used < 65536)
        pc[used++] = (uintptr_t)frame->uc_mcontext.gregs[REG_RIP] - base;
}

__attribute__((constructor)) static void start(void) {
    dl_iterate_phdr(locate, NULL);
    struct sigaction sa = {.sa_sigaction = sample, .sa_flags = SA_SIGINFO | SA_RESTART};
    struct itimerval timer = {{0, 1000}, {0, 1000}};
    if (sigaction(SIGPROF, &sa, NULL) || setitimer(ITIMER_PROF, &timer, NULL))
        abort();
}
__attribute__((destructor)) static void stop(void) {
    struct itimerval timer = {0};
    setitimer(ITIMER_PROF, &timer, NULL);
    FILE *out = fopen(getenv("TEP_SAMPLE_FILE"), "ab");
    if (!out) abort();
    fwrite(pc, sizeof(*pc), used, out);
    fclose(out);
}
