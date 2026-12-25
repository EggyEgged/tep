// Amortize starting the small wait4 parent over a row. Every observation
// still gets a fresh address space and its own driver warmups and counters.
#define _GNU_SOURCE
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

// schedule, case, size, seed, expected checksum, then (absolute dir, reps) pairs
int main(int argc, char **argv) {
    if (argc < 8 || argc % 2) return 2;
    for (const char *step = argv[1]; *step; ++step) {
        int index = 6 + 2 * (*step - '0');
        if (*step < '0' || *step > '9' || index + 1 >= argc || chdir(argv[index])) return 2;
        struct timespec start, end;
        struct rusage usage;
        int status;
        if (clock_gettime(CLOCK_MONOTONIC, &start)) return 2;
        pid_t pid = fork();
        if (pid < 0) return 2;
        if (!pid) {
            execl("./bench", "./bench", argv[2], argv[3], argv[4], argv[5], argv[index+1], NULL);
            perror("exec bench");
            _exit(127);
        }
        if (wait4(pid, &status, 0, &usage) != pid || clock_gettime(CLOCK_MONOTONIC, &end)) return 2;
        if (!WIFEXITED(status) || WEXITSTATUS(status)) {
            fprintf(stderr, "driver failed in %s at trial %td\n", argv[index], step - argv[1]);
            return 1;
        }
        // Emit the process metrics immediately after this child's result line.
        printf("%lld %ld\n", 1000000000LL * (end.tv_sec - start.tv_sec) +
               end.tv_nsec - start.tv_nsec, usage.ru_maxrss);
        if (fflush(stdout)) return 2;
    }
}
