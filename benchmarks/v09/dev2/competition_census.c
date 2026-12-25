// Separate, untimed observers of compiler invocations and their own descendants.
// Never count the sampling process. No attachment to pre-existing processes.
#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <linux/perf_event.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ptrace.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static int hardware(char **cmd) {
    int go[2];
    if (pipe(go)) return 1;
    pid_t pid = fork();
    if (pid < 0) return 1;
    if (!pid) {
        char c;
        close(go[1]);
        if (read(go[0], &c, 1) != 1) _exit(1);
        close(go[0]);
        execv(cmd[0], cmd);
        _exit(127);
    }
    close(go[0]);
    unsigned events[] = {PERF_COUNT_HW_CPU_CYCLES, PERF_COUNT_HW_INSTRUCTIONS,
                         PERF_COUNT_HW_BRANCH_MISSES, PERF_COUNT_HW_CACHE_MISSES};
    const char *names[] = {"cycles", "instructions", "branch_misses", "cache_misses"};
    int fd[4], errors[4];
    for (int i = 0; i < 4; ++i) {
        // Group reads conflict with inheritance. Use separate reads, accept
        // only full coverage and keep unsupported events explicitly absent.
        struct perf_event_attr attr = {
            .type = PERF_TYPE_HARDWARE, .size = sizeof(attr), .config = events[i],
            .disabled = 1, .enable_on_exec = 1, .inherit = 1,
            .exclude_kernel = 1, .exclude_hv = 1,
            .read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | PERF_FORMAT_TOTAL_TIME_RUNNING,
        };
        fd[i] = syscall(SYS_perf_event_open, &attr, pid, -1, -1, 0);
        errors[i] = fd[i] < 0 ? errno : 0;
    }
    if (write(go[1], "!", 1) != 1) return 1;
    close(go[1]);
    struct rusage usage;
    int status;
    if (wait4(pid, &status, 0, &usage) != pid || !WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    printf("{\"wait4_peak_kib\":%ld,\"minor_faults\":%ld,\"major_faults\":%ld",
           usage.ru_maxrss, usage.ru_minflt, usage.ru_majflt);
    for (int i = 0; i < 4; ++i) {
        uint64_t v[3] = {0};
        if (fd[i] >= 0 && read(fd[i], v, sizeof(v)) != sizeof(v)) errors[i] = errno ? errno : EIO;
        printf(",\"%s\":", names[i]);
        if (!errors[i] && v[1] && v[1] == v[2]) printf("%" PRIu64, v[0]);
        else printf("null,\"%s_unavailable\":{\"errno\":%d,\"enabled\":%" PRIu64
                    ",\"running\":%" PRIu64 "}", names[i], errors[i], v[1], v[2]);
        if (fd[i] >= 0) close(fd[i]);
    }
    puts("}");
    return 0;
}

#if defined(__linux__) && defined(__x86_64__)
static int census(char **cmd) {
    // Count syscall numbers only. Run separately because stepping at each
    // boundary materially changes scheduling, CPU time and page residency.
    pid_t root = fork();
    if (root < 0) return 1;
    if (!root) {
        if (ptrace(PTRACE_TRACEME, 0, 0, 0)) _exit(77);
        raise(SIGSTOP);
        execv(cmd[0], cmd);
        _exit(127);
    }
    int status;
    if (waitpid(root, &status, 0) != root || !WIFSTOPPED(status)) return 77;
    int options = PTRACE_O_TRACESYSGOOD | PTRACE_O_TRACEFORK | PTRACE_O_TRACEVFORK |
                  PTRACE_O_TRACECLONE | PTRACE_O_TRACEEXEC | PTRACE_O_EXITKILL;
    if (ptrace(PTRACE_SETOPTIONS, root, 0, options) ||
        ptrace(PTRACE_SYSCALL, root, 0, 0)) return 77;
    int result = 1;
    long total = 0, execs = 0, tasks = 0, reads = 0, writes = 0, stats = 0, opens = 0,
         closes = 0, names = 0, walks = 0, paths = 0;
    for (;;) {
        pid_t pid = waitpid(-1, &status, __WALL);
        if (pid < 0 && errno == EINTR) continue;
        if (pid < 0 && errno == ECHILD) break;
        if (pid < 0) return 1;
        if (WIFEXITED(status) || WIFSIGNALED(status)) {
            if (pid == root && WIFEXITED(status)) result = WEXITSTATUS(status);
            continue;
        }
        if (!WIFSTOPPED(status)) return 1;
        int signal = WSTOPSIG(status);
        unsigned event = (unsigned)status >> 16;
        if (event || signal == SIGSTOP) {
            if (event == PTRACE_EVENT_EXEC) execs++;
            if (event == PTRACE_EVENT_FORK || event == PTRACE_EVENT_VFORK ||
                event == PTRACE_EVENT_CLONE) tasks++;
            signal = 0;
        } else if (signal == (SIGTRAP | 0x80)) {
            struct __ptrace_syscall_info info;
            if (ptrace(PTRACE_GET_SYSCALL_INFO, pid, sizeof(info), &info) < 0) return 77;
            if (info.op == PTRACE_SYSCALL_INFO_ENTRY) {
                total++;
                switch (info.entry.nr) {
                    case SYS_read: case SYS_readv: case SYS_pread64: reads++; break;
                    case SYS_write: case SYS_writev: case SYS_pwrite64: writes++; break;
                    case SYS_stat: case SYS_fstat: case SYS_lstat:
                    case SYS_statx: case SYS_newfstatat: stats++; break;
                    case SYS_open: case SYS_openat: case SYS_openat2: opens++; break;
                    case SYS_close: closes++; break;
                    case SYS_rename: case SYS_renameat: case SYS_renameat2:
                    case SYS_mkdir: case SYS_mkdirat: case SYS_rmdir:
                    case SYS_unlink: case SYS_unlinkat: names++; break;
                    case SYS_getdents: case SYS_getdents64: walks++; break;
                    case SYS_access: case SYS_faccessat: case SYS_faccessat2:
                    case SYS_readlink: case SYS_readlinkat: paths++; break;
                }
            }
            signal = 0;
        }
        if (ptrace(PTRACE_SYSCALL, pid, 0, signal) && errno != ESRCH) return 1;
    }
    if (result) return 1;
    printf("{\"syscalls\":%ld,\"executions\":%ld,\"new_tasks\":%ld,\"reads\":%ld,"
           "\"writes\":%ld,\"stats\":%ld,\"opens\":%ld,\"closes\":%ld,"
           "\"namespace_changes\":%ld,\"directory_reads\":%ld,\"path_probes\":%ld}\n",
           total, execs, tasks, reads, writes, stats, opens, closes, names, walks, paths);
    return 0;
}
#endif

int main(int argc, char **argv) {
    if (argc < 4) return 1;
    if (!strcmp(argv[1], "hardware")) return hardware(argv + 2);
#if defined(__linux__) && defined(__x86_64__)
    if (!strcmp(argv[1], "syscalls")) return census(argv + 2);
#endif
    return 77;
}
