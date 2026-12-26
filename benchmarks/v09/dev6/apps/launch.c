// wait4 from a small parent. Launching directly from a large Python process
// can inflate the apparent peak RSS of a small child at fork.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct timespec start, end;
    struct rusage usage;
    int status;
    if (clock_gettime(CLOCK_MONOTONIC, &start)) return 2;
    pid_t pid = fork();
    if (pid < 0) return 2;
    if (!pid) {
        execvp(argv[1], argv + 1);
        perror(argv[1]);
        _exit(127);
    }
    if (wait4(pid, &status, 0, &usage) != pid || clock_gettime(CLOCK_MONOTONIC, &end)) return 2;
    if (!WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    fprintf(stderr, "%lld %ld %ld %ld %ld %ld\n", 1000000000LL * (end.tv_sec - start.tv_sec) +
            end.tv_nsec - start.tv_nsec, usage.ru_maxrss,
            usage.ru_utime.tv_sec * 1000000L + usage.ru_utime.tv_usec,
            usage.ru_stime.tv_sec * 1000000L + usage.ru_stime.tv_usec,
            usage.ru_nvcsw, usage.ru_nivcsw);
}
