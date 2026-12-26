// As in dev3/launch.c, start each sample from a small C parent. wait4
// accounts for the whole process including worker threads and warmups.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static long long now_ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return t.tv_sec * 1000000000LL + t.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc < 8 || argc % 2) return 2;
    for (char *next = argv[1]; *next; next++) {
        int i = 6 + 2 * (*next - '0');
        if (i < 6 || i + 1 >= argc) return 2;
        struct rusage u;
        long long start = now_ns();
        pid_t pid = fork();
        if (pid < 0) return 2;
        if (!pid) {
            execl(argv[i], argv[i], argv[2], argv[3], argv[4], argv[5], argv[i + 1], NULL);
            _exit(127);
        }
        int status;
        if (wait4(pid, &status, 0, &u) != pid || !WIFEXITED(status) || WEXITSTATUS(status)) return 3;
        printf("%lld %ld %ld %ld %ld %ld\n", now_ns() - start, u.ru_maxrss,
               u.ru_utime.tv_sec * 1000000L + u.ru_utime.tv_usec,
               u.ru_stime.tv_sec * 1000000L + u.ru_stime.tv_usec, u.ru_nvcsw, u.ru_nivcsw);
        if (fflush(stdout)) return 2;
    }
}
