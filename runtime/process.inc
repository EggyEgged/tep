// Process execution with shared entry points and platform-specific adapters.
#ifndef _WIN32
// Synchronous capture uses nonblocking pipe2(O_CLOEXEC|O_NONBLOCK) + poll(2)
// to feed stdin and drain stdout/stderr concurrently with byte caps and deadlines.
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <sys/wait.h>

#endif

// Matches the LLVM tuple (u64, Vec[u8], Vec[u8]) in check/host.rs.
typedef struct {
    uint64_t status;
    TepBuffer out, err;
} TepOutput;

// Matches the LLVM tuple (u32, u64) in check/host.rs.
typedef struct {
    uint32_t done;
    uint64_t status;
} TepWaitResult;

#ifdef _WIN32
typedef DWORD TepProcessId;
#include "winprocess.inc"
#else
typedef pid_t TepProcessId;
static void close_fd_quiet(int *fd) {
    if (*fd >= 0) {
        close(*fd);
        *fd = -1;
    }
}

static int decode_wait_status(int code, uint64_t *status) {
    if (WIFEXITED(code)) {
        *status = (uint64_t)WEXITSTATUS(code);
        return 0;
    }
    if (WIFSIGNALED(code)) {
        *status = 128u + (uint64_t)WTERMSIG(code);
        return 0;
    }
    return ECHILD;
}

static void kill_and_reap(pid_t child, int *in_fd, int *out_fd, int *err_fd) {
    kill(child, SIGKILL);
    close_fd_quiet(in_fd);
    close_fd_quiet(out_fd);
    close_fd_quiet(err_fd);
    int code;
    while (waitpid(child, &code, 0) == -1 && errno == EINTR) {}
}

static int wait_child_blocking(pid_t child, uint64_t *status) {
    int code;
    while (waitpid(child, &code, 0) == -1) {
        if (errno == EINTR) continue;
        return io_failure();
    }
    return decode_wait_status(code, status);
}

static int monotonic_now_ns(uint64_t *out) {
    return clock_ns(CLOCK_MONOTONIC, out);
}

static int make_pipe(int fds[2]) {
#ifdef __APPLE__
    if (darwin_pipe(fds)) return io_failure();
#else
    if (pipe2(fds, O_CLOEXEC | O_NONBLOCK) != 0) return io_failure();
#endif
    return 0;
}

static void free_str_list(char **list, size_t len) {
    if (!list) return;
    for (size_t i = 0; i < len; ++i) free(list[i]);
    free(list);
}

static int match_env_key(const char *entry, const char *key, size_t key_len) {
    return strncmp(entry, key, key_len) == 0 && entry[key_len] == '=';
}

static int set_env_entry(char ***list, size_t *len, size_t *cap, const char *kv, size_t kv_len) {
    const char *eq = memchr(kv, '=', kv_len);
    if (!eq || eq == kv) return EINVAL;
    size_t key_len = (size_t)(eq - kv);
    char *copy = malloc(kv_len + 1);
    if (!copy) return ENOMEM;
    memcpy(copy, kv, kv_len);
    copy[kv_len] = 0;
    for (size_t i = 0; i < *len; ++i) {
        if (match_env_key((*list)[i], kv, key_len)) {
            free((*list)[i]);
            (*list)[i] = copy;
            return 0;
        }
    }
    if (*len + 1 >= *cap) {
        size_t next_cap = *cap ? *cap * 2 : 16;
        if (next_cap <= *len + 1 || next_cap > SIZE_MAX / sizeof(char *)) {
            free(copy);
            return ENOMEM;
        }
        char **next = realloc(*list, next_cap * sizeof(char *));
        if (!next) { free(copy); return ENOMEM; }
        *list = next;
        *cap = next_cap;
    }
    (*list)[(*len)++] = copy;
    return 0;
}

static int build_envp(uint32_t clear_env,
                      const TepBuffer *removed, size_t rem_count,
                      const TepBuffer *set_env, size_t set_count,
                      char ***out_env, size_t *out_len) {
    char **list = NULL;
    size_t len = 0, cap = 0;
    int error = 0;
    if (!clear_env && environ) {
        for (char **e = environ; *e && !error; ++e) {
            error = set_env_entry(&list, &len, &cap, *e, strlen(*e));
        }
    }
    for (size_t i = 0; i < rem_count && !error; ++i) {
        if (!removed[i].len || memchr(removed[i].data, 0, removed[i].len) ||
            memchr(removed[i].data, '=', removed[i].len)) {
            error = EINVAL;
            break;
        }
        const char *key = (const char *)removed[i].data;
        size_t klen = removed[i].len;
        size_t dst = 0;
        for (size_t j = 0; j < len; ++j) {
            if (match_env_key(list[j], key, klen)) free(list[j]);
            else list[dst++] = list[j];
        }
        len = dst;
    }
    for (size_t i = 0; i < set_count && !error; ++i) {
        if (!set_env[i].len || memchr(set_env[i].data, 0, set_env[i].len)) {
            error = EINVAL;
            break;
        }
        error = set_env_entry(&list, &len, &cap, (const char *)set_env[i].data, set_env[i].len);
    }
    if (!error) {
        char **final_list = realloc(list, (len + 1) * sizeof(char *));
        if (!final_list) error = ENOMEM;
        else {
            list = final_list;
            list[len] = NULL;
            *out_env = list;
            *out_len = len;
            return 0;
        }
    }
    free_str_list(list, len);
    return error;
}

static int add_dup_fd(posix_spawn_file_actions_t *actions, int src, int dest) {
    if (src <= STDERR_FILENO) return EBADF;
    return posix_spawn_file_actions_adddup2(actions, src, dest);
}

static int set_blocking_cloexec(int fd) {
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0) return io_failure();
    if (fcntl(fd, F_SETFL, flags & ~O_NONBLOCK) < 0) return io_failure();
    return 0;
}

// Clear O_NONBLOCK on child's stdio target inside spawn isn't possible via dup2
// of a separate pipe unless we clear it on the child end before spawning.
static int prepare_child_fd(int fd) {
    return set_blocking_cloexec(fd);
}

static int drain_pipe(int *fd, TepBuffer *dst, size_t max_bytes, int *hit_cap) {
    unsigned char chunk[8192];
    for (;;) {
        ssize_t got = read(*fd, chunk, sizeof chunk);
        if (got > 0) {
            if ((size_t)got > max_bytes - dst->len) {
                *hit_cap = 1;
                return EMSGSIZE;
            }
            if (!tep_rt_append(dst, chunk, (size_t)got, 1)) return ENOMEM;
            continue;
        }
        if (got == 0) {
            close_fd_quiet(fd);
            return 0;
        }
        if (errno == EINTR) continue;
        if (errno == EAGAIN || errno == EWOULDBLOCK) return 0;
        return io_failure();
    }
}

static int feed_stdin(int *fd, const unsigned char *data, size_t len, size_t *sent) {
    while (*sent < len) {
        ssize_t wrote = write(*fd, data + *sent, len - *sent);
        if (wrote > 0) {
            *sent += (size_t)wrote;
            continue;
        }
        if (wrote == 0) {
            close_fd_quiet(fd);
            return 0;
        }
        if (errno == EINTR) continue;
        if (errno == EAGAIN || errno == EWOULDBLOCK) return 0;
        if (errno == EPIPE) {
            close_fd_quiet(fd);
            return 0;
        }
        return io_failure();
    }
    close_fd_quiet(fd);
    return 0;
}

static int setup_spawn_common(const unsigned char *program, size_t n,
                              const TepBuffer *args, size_t count,
                              const unsigned char *dir, size_t dir_len,
                              uint32_t clear_env,
                              const TepBuffer *removed, size_t rem_count,
                              const TepBuffer *set_env, size_t set_count,
                              char ***out_argv, char **out_cwd,
                              char ***out_env, size_t *out_env_len,
                              posix_spawn_file_actions_t *actions,
                              posix_spawnattr_t *attr,
                              sigset_t *oldmask) {
    if (count > SIZE_MAX / sizeof(char *) - 2) return E2BIG;
    char **argv = calloc(count + 2, sizeof(*argv));
    if (!argv) return ENOMEM;
    char *cwd = NULL;
    char **envp = NULL;
    size_t env_len = 0;
    int error = posix_spawn_file_actions_init(actions);
    if (error) { free(argv); return error; }
    error = posix_spawnattr_init(attr);
    if (error) {
        posix_spawn_file_actions_destroy(actions);
        free(argv);
        return error;
    }
    error = terminated(program, n, &argv[0]);
    for (size_t i = 0; i < count && !error; ++i)
        error = terminated(args[i].data, args[i].len, &argv[i + 1]);
    if (!error && dir_len) {
        error = terminated(dir, dir_len, &cwd);
        if (!error) error = posix_spawn_file_actions_addchdir_np(actions, cwd);
    }
    if (!error && (clear_env || rem_count || set_count)) {
        error = build_envp(clear_env, removed, rem_count, set_env, set_count, &envp, &env_len);
    }
    if (!error) {
        // Restore default SIGPIPE and unblock SIGPIPE in the spawned child.
        sigset_t defset, childmask;
        sigemptyset(&defset);
        sigaddset(&defset, SIGPIPE);
        childmask = *oldmask;
        sigdelset(&childmask, SIGPIPE);
        error = posix_spawnattr_setsigdefault(attr, &defset);
        if (!error) error = posix_spawnattr_setsigmask(attr, &childmask);
        if (!error) {
            short flags = POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK;
#ifdef __APPLE__
            flags |= POSIX_SPAWN_CLOEXEC_DEFAULT;
            error = posix_spawn_file_actions_addinherit_np(actions, STDIN_FILENO);
            if (!error) error = posix_spawn_file_actions_addinherit_np(actions, STDOUT_FILENO);
            if (!error) error = posix_spawn_file_actions_addinherit_np(actions, STDERR_FILENO);
#endif
            if (!error) error = posix_spawnattr_setflags(attr, flags);
        }
    }
    if (error) {
        posix_spawnattr_destroy(attr);
        posix_spawn_file_actions_destroy(actions);
        for (size_t i = 0; i <= count; ++i) free(argv[i]);
        free(argv);
        free(cwd);
        free_str_list(envp, env_len);
        return error;
    }
    *out_argv = argv;
    *out_cwd = cwd;
    *out_env = envp;
    *out_env_len = env_len;
    return 0;
}

static int process_run_ex(const unsigned char *program, size_t n,
                          const TepBuffer *args, size_t count,
                          const unsigned char *dir, size_t dir_len,
                          uint32_t clear_env,
                          const TepBuffer *removed, size_t rem_count,
                          const TepBuffer *set_env, size_t set_count,
                          uint32_t stdin_mode,
                          const unsigned char *stdin_data, size_t stdin_len,
                          size_t max_bytes, uint64_t timeout_ms,
                          uint64_t *status, TepOutput *capture,
                          pid_t *out_pid) {
    if (stdin_mode > 2) return EINVAL;
    if (stdin_mode == 2 && !stdin_data && stdin_len) return EINVAL;

    sigset_t pipe_mask, oldmask, pending_before;
    sigemptyset(&pipe_mask);
    sigaddset(&pipe_mask, SIGPIPE);
    sigemptyset(&oldmask);
    sigemptyset(&pending_before);
    int had_sigpipe_pending = 0;
    if (sigprocmask(SIG_BLOCK, &pipe_mask, &oldmask) != 0) return io_failure();
    if (sigpending(&pending_before) == 0 && sigismember(&pending_before, SIGPIPE) == 1)
        had_sigpipe_pending = 1;

    char **argv = NULL, **envp = NULL, *cwd = NULL;
    size_t env_len = 0;
    posix_spawn_file_actions_t actions;
    posix_spawnattr_t attr;
    int error = setup_spawn_common(program, n, args, count, dir, dir_len,
                                   clear_env, removed, rem_count, set_env, set_count,
                                   &argv, &cwd, &envp, &env_len, &actions, &attr, &oldmask);
    if (error) {
        sigprocmask(SIG_SETMASK, &oldmask, NULL);
        return error;
    }

    int in_pipe[2] = {-1, -1};
    int out_pipe[2] = {-1, -1};
    int err_pipe[2] = {-1, -1};
    FILE *spawn_stdin = NULL;
    int null_fd = -1;

    if (!error && stdin_mode == 1) {
        do { null_fd = open("/dev/null", O_RDONLY | O_CLOEXEC); } while (null_fd < 0 && errno == EINTR);
        if (null_fd < 0) error = io_failure();
        else error = add_dup_fd(&actions, null_fd, STDIN_FILENO);
    } else if (!error && stdin_mode == 2) {
        if (out_pid) {
            // For async spawn, buffer stdin in an anonymous tmpfile so large input cannot deadlock.
            spawn_stdin = tmpfile();
            if (!spawn_stdin) error = io_failure();
            else {
                int sfd = fileno(spawn_stdin);
                if (sfd <= STDERR_FILENO) error = EBADF;
                else if (fcntl(sfd, F_SETFD, FD_CLOEXEC) == -1) error = io_failure();
                else if (stdin_len && (error = write_all(spawn_stdin, stdin_data, stdin_len))) {}
                else if (fflush(spawn_stdin) || fseek(spawn_stdin, 0, SEEK_SET)) error = io_failure();
                else error = add_dup_fd(&actions, sfd, STDIN_FILENO);
            }
        } else {
            error = make_pipe(in_pipe);
            if (!error) error = prepare_child_fd(in_pipe[0]);
            if (!error) error = add_dup_fd(&actions, in_pipe[0], STDIN_FILENO);
        }
    }

    if (!error && capture) {
        error = make_pipe(out_pipe);
        if (!error) error = prepare_child_fd(out_pipe[1]);
        if (!error) error = add_dup_fd(&actions, out_pipe[1], STDOUT_FILENO);
        if (!error) error = make_pipe(err_pipe);
        if (!error) error = prepare_child_fd(err_pipe[1]);
        if (!error) error = add_dup_fd(&actions, err_pipe[1], STDERR_FILENO);
    }

    pid_t child = -1;
    if (!error) {
        error = posix_spawnp(&child, argv[0], &actions, &attr, argv, envp ? envp : environ);
    }

    posix_spawnattr_destroy(&attr);
    posix_spawn_file_actions_destroy(&actions);
    for (size_t i = 0; i <= count; ++i) free(argv[i]);
    free(argv);
    free(cwd);
    free_str_list(envp, env_len);
    close_fd_quiet(&null_fd);
    if (spawn_stdin) fclose(spawn_stdin);
    close_fd_quiet(&in_pipe[0]);
    close_fd_quiet(&out_pipe[1]);
    close_fd_quiet(&err_pipe[1]);

    if (error) {
        close_fd_quiet(&in_pipe[1]);
        close_fd_quiet(&out_pipe[0]);
        close_fd_quiet(&err_pipe[0]);
        sigprocmask(SIG_SETMASK, &oldmask, NULL);
        return error;
    }

    if (out_pid) {
        *out_pid = child;
        sigprocmask(SIG_SETMASK, &oldmask, NULL);
        return 0;
    }

    uint64_t deadline = 0;
    if (timeout_ms > 0) {
        uint64_t now_ns = 0;
        error = monotonic_now_ns(&now_ns);
        if (error) {
            kill_and_reap(child, &in_pipe[1], &out_pipe[0], &err_pipe[0]);
            goto restore_sig;
        }
        if (timeout_ms > (UINT64_MAX - now_ns) / 1000000ULL) deadline = UINT64_MAX;
        else deadline = now_ns + timeout_ms * 1000000ULL;
    }

    size_t sent = 0;
    int reaped = 0;
    int hit_cap = 0;
    int timed_out = 0;
    if (in_pipe[1] >= 0 && stdin_len == 0) close_fd_quiet(&in_pipe[1]);

    while (!error && (in_pipe[1] >= 0 || out_pipe[0] >= 0 || err_pipe[0] >= 0 || (timeout_ms > 0 && !reaped))) {
        int poll_ms = -1;
        if (timeout_ms > 0) {
            uint64_t now_ns = 0;
            error = monotonic_now_ns(&now_ns);
            if (error) break;
            if (now_ns >= deadline) {
                timed_out = 1;
                error = ETIMEDOUT;
                break;
            }
            uint64_t rem_ns = deadline - now_ns;
            uint64_t rem_ms = (rem_ns + 999999ULL) / 1000000ULL;
            if (rem_ms > (uint64_t)INT_MAX) rem_ms = (uint64_t)INT_MAX;
            poll_ms = (int)rem_ms;
        }

        struct pollfd fds[3];
        int map[3];
        nfds_t nfds = 0;
        if (in_pipe[1] >= 0) {
            fds[nfds] = (struct pollfd){.fd = in_pipe[1], .events = POLLOUT, .revents = 0};
            map[nfds++] = 0;
        }
        if (out_pipe[0] >= 0) {
            fds[nfds] = (struct pollfd){.fd = out_pipe[0], .events = POLLIN, .revents = 0};
            map[nfds++] = 1;
        }
        if (err_pipe[0] >= 0) {
            fds[nfds] = (struct pollfd){.fd = err_pipe[0], .events = POLLIN, .revents = 0};
            map[nfds++] = 2;
        }

        if (nfds == 0) {
            int code;
            pid_t rc = waitpid(child, &code, WNOHANG);
            if (rc == child) {
                error = decode_wait_status(code, status);
                reaped = 1;
                break;
            }
            if (rc == -1 && errno != EINTR) {
                error = io_failure();
                break;
            }
            int wait_ms = poll_ms > 20 ? 20 : poll_ms;
            struct timespec ts = {0, (long)wait_ms * 1000000L};
            if (wait_ms > 0) nanosleep(&ts, NULL);
            continue;
        }

        int ready = poll(fds, nfds, poll_ms);
        if (ready < 0) {
            if (errno == EINTR) continue;
            error = io_failure();
            break;
        }
        if (ready == 0) {
            if (timeout_ms > 0) {
                uint64_t now_ns = 0;
                error = monotonic_now_ns(&now_ns);
                if (!error && now_ns >= deadline) {
                    timed_out = 1;
                    error = ETIMEDOUT;
                }
            }
            continue;
        }
        for (nfds_t i = 0; i < nfds && !error; ++i) {
            short re = fds[i].revents;
            if (!re) continue;
            if (map[i] == 0) {
                if (re & (POLLERR | POLLHUP | POLLNVAL)) close_fd_quiet(&in_pipe[1]);
                else if (re & POLLOUT) error = feed_stdin(&in_pipe[1], stdin_data, stdin_len, &sent);
            } else if (map[i] == 1 && capture) {
                if (re & (POLLIN | POLLERR | POLLHUP))
                    error = drain_pipe(&out_pipe[0], &capture->out, max_bytes, &hit_cap);
                else if (re & POLLNVAL) close_fd_quiet(&out_pipe[0]);
            } else if (map[i] == 2 && capture) {
                if (re & (POLLIN | POLLERR | POLLHUP))
                    error = drain_pipe(&err_pipe[0], &capture->err, max_bytes, &hit_cap);
                else if (re & POLLNVAL) close_fd_quiet(&err_pipe[0]);
            }
        }
    }

    if (error || hit_cap || timed_out) {
        if (!reaped) kill_and_reap(child, &in_pipe[1], &out_pipe[0], &err_pipe[0]);
        else {
            close_fd_quiet(&in_pipe[1]);
            close_fd_quiet(&out_pipe[0]);
            close_fd_quiet(&err_pipe[0]);
        }
    } else {
        close_fd_quiet(&in_pipe[1]);
        close_fd_quiet(&out_pipe[0]);
        close_fd_quiet(&err_pipe[0]);
        if (!reaped) error = wait_child_blocking(child, status);
    }

restore_sig:
    if (!had_sigpipe_pending && sigismember(&oldmask, SIGPIPE) == 0) {
#ifdef __APPLE__
        sigset_t pending;
        int sig;
        if (!sigpending(&pending) && sigismember(&pending, SIGPIPE))
            (void)sigwait(&pipe_mask, &sig);
#else
        struct timespec zero = {0, 0};
        while (sigtimedwait(&pipe_mask, NULL, &zero) == -1 && errno == EINTR) {}
#endif
    }
    sigprocmask(SIG_SETMASK, &oldmask, NULL);
    return error;
}

#endif

int tep_rt_process_status(const unsigned char *p, size_t n, const TepBuffer *args,
                          size_t count, const unsigned char *dir, size_t len,
                          uint64_t *status) {
    *status = 0;
    return process_run_ex(p, n, args, count, dir, len, 0, NULL, 0, NULL, 0,
                          0, NULL, 0, 0, 0, status, NULL, NULL);
}

int tep_rt_process_output(const unsigned char *p, size_t n, const TepBuffer *args,
                          size_t count, const unsigned char *dir, size_t len,
                          TepOutput *capture) {
    capture->status = 0;
    tep_rt_buffer(&capture->out, 0, 1);
    tep_rt_buffer(&capture->err, 0, 1);
    int error = process_run_ex(p, n, args, count, dir, len, 0, NULL, 0, NULL, 0,
                               0, NULL, 0, 67108864u, 0, &capture->status, capture, NULL);
    if (error) {
        finish_bytes(&capture->out, 0, error);
        finish_bytes(&capture->err, 0, error);
        capture->status = 0;
    }
    return error;
}

int tep_rt_process_status_ex(const unsigned char *p, size_t n,
                             const TepBuffer *args, size_t count,
                             const unsigned char *dir, size_t dir_len,
                             uint32_t clear_env,
                             const TepBuffer *removed, size_t rem_count,
                             const TepBuffer *set_env, size_t set_count,
                             uint32_t stdin_mode,
                             const unsigned char *stdin_data, size_t stdin_len,
                             uint64_t timeout_ms, uint64_t *status) {
    *status = 0;
    return process_run_ex(p, n, args, count, dir, dir_len,
                          clear_env, removed, rem_count, set_env, set_count,
                          stdin_mode, stdin_data, stdin_len,
                          0, timeout_ms, status, NULL, NULL);
}

int tep_rt_process_output_ex(const unsigned char *p, size_t n,
                             const TepBuffer *args, size_t count,
                             const unsigned char *dir, size_t dir_len,
                             uint32_t clear_env,
                             const TepBuffer *removed, size_t rem_count,
                             const TepBuffer *set_env, size_t set_count,
                             uint32_t stdin_mode,
                             const unsigned char *stdin_data, size_t stdin_len,
                             size_t max_bytes, uint64_t timeout_ms,
                             TepOutput *capture) {
    capture->status = 0;
    tep_rt_buffer(&capture->out, 0, 1);
    tep_rt_buffer(&capture->err, 0, 1);
    int error = process_run_ex(p, n, args, count, dir, dir_len,
                               clear_env, removed, rem_count, set_env, set_count,
                               stdin_mode, stdin_data, stdin_len,
                               max_bytes, timeout_ms, &capture->status, capture, NULL);
    if (error) {
        finish_bytes(&capture->out, 0, error);
        finish_bytes(&capture->err, 0, error);
        capture->status = 0;
    }
    return error;
}

int tep_rt_process_spawn(const unsigned char *p, size_t n,
                         const TepBuffer *args, size_t count,
                         const unsigned char *dir, size_t dir_len,
                         uint32_t clear_env,
                         const TepBuffer *removed, size_t rem_count,
                         const TepBuffer *set_env, size_t set_count,
                         uint32_t stdin_mode,
                         const unsigned char *stdin_data, size_t stdin_len,
                         uint64_t *out_pid) {
    *out_pid = 0;
    TepProcessId child = 0;
    int error = process_run_ex(p, n, args, count, dir, dir_len,
                               clear_env, removed, rem_count, set_env, set_count,
                               stdin_mode, stdin_data, stdin_len,
                               0, 0, NULL, NULL, &child);
    if (!error) *out_pid = (uint64_t)child;
    return error;
}

#ifndef _WIN32
static int check_pid(uint64_t pid, pid_t *out) {
    if (pid == 0 || pid > (uint64_t)INT_MAX) return EINVAL;
    *out = (pid_t)pid;
    return 0;
}

int tep_rt_child_wait(uint64_t pid, uint64_t *status) {
    *status = 0;
    pid_t p;
    int error = check_pid(pid, &p);
    if (error) return error;
    return wait_child_blocking(p, status);
}

int tep_rt_child_try_wait(uint64_t pid, TepWaitResult *out) {
    *out = (TepWaitResult){0, 0};
    pid_t p;
    int error = check_pid(pid, &p);
    if (error) return error;
    int code;
    pid_t rc;
    do { rc = waitpid(p, &code, WNOHANG); } while (rc == -1 && errno == EINTR);
    if (rc == 0) return 0;
    if (rc == -1) return io_failure();
    uint64_t status = 0;
    error = decode_wait_status(code, &status);
    if (error) return error;
    out->done = 1;
    out->status = status;
    return 0;
}

int tep_rt_child_wait_timeout(uint64_t pid, uint64_t timeout_ms, TepWaitResult *out) {
    *out = (TepWaitResult){0, 0};
    pid_t p;
    int error = check_pid(pid, &p);
    if (error) return error;
    uint64_t now_ns = 0;
    error = monotonic_now_ns(&now_ns);
    if (error) return error;
    uint64_t deadline = timeout_ms > (UINT64_MAX - now_ns) / 1000000ULL
        ? UINT64_MAX : now_ns + timeout_ms * 1000000ULL;
    uint64_t sleep_ms = 1;
    for (;;) {
        error = tep_rt_child_try_wait(pid, out);
        if (error || out->done) return error;
        error = monotonic_now_ns(&now_ns);
        if (error) return error;
        if (now_ns >= deadline) return 0;
        uint64_t rem_ms = (deadline - now_ns + 999999ULL) / 1000000ULL;
        uint64_t wait_ms = sleep_ms < rem_ms ? sleep_ms : rem_ms;
        struct timespec ts = {(time_t)(wait_ms / 1000u), (long)((wait_ms % 1000u) * 1000000u)};
        nanosleep(&ts, NULL);
        if (sleep_ms < 10) sleep_ms += 1;
    }
}

int tep_rt_child_kill(uint64_t pid) {
    pid_t p;
    int error = check_pid(pid, &p);
    if (error) return error;
    if (kill(p, SIGKILL) != 0) return io_failure();
    return 0;
}
#endif
