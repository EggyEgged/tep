// Tiny Linux parent keeps Python's pre-exec RSS out of the child's high-water mark.
// The diagnostic probe records when the first complete line naming the fault arrives.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static long long now(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) exit(125);
    return 1000000000LL * ts.tv_sec + ts.tv_nsec;
}

static long long micros(struct timeval t) {
    return 1000000LL * t.tv_sec + t.tv_usec;
}

int main(int argc, char **argv) {
    if (argc < 3) return 125;
    int diagnostic = !strcmp(argv[1], "diagnostic");
    int channel[2];
    if (diagnostic && pipe(channel)) return 125;
    long long start = now();
    pid_t pid = fork();
    if (pid < 0) return 125;
    if (!pid) {
        if (diagnostic) {
            close(channel[0]);
            if (dup2(channel[1], STDERR_FILENO) < 0) _exit(125);
            close(channel[1]);
        }
        execvp(argv[2], argv + 2);
        perror(argv[2]);
        _exit(127);
    }
    long long first = 0;
    if (diagnostic) {
        close(channel[1]);
        FILE *stream = fdopen(channel[0], "r");
        if (!stream) return 125;
        char *line = NULL;
        size_t cap = 0;
        while (getline(&line, &cap, stream) >= 0) {
            if (!first && strstr(line, "missing_value")) first = now() - start;
            fputs(line, stderr);
        }
        free(line);
        fclose(stream);
    }
    struct rusage usage;
    int status;
    if (wait4(pid, &status, 0, &usage) != pid || !WIFEXITED(status)) return 125;
    long long wall = now() - start;
    int code = WEXITSTATUS(status);
    if (diagnostic ? (!first || code != 1) : code != 0) return 1;
    fprintf(stderr, "\nTEP_OBS %lld %lld %ld %lld\n", wall,
            (micros(usage.ru_utime) + micros(usage.ru_stime)) * 1000,
            usage.ru_maxrss, first);
}
