// Synchronous process implementation for the Linux host. Captures use
// anonymous temporary files so filling either stream cannot block the other.
#include <spawn.h>
#include <sys/wait.h>
#include <fcntl.h>

// Matches the LLVM tuple (u64, Vec[u8], Vec[u8]) in check/host.rs.
typedef struct {
    uint64_t status;
    TepBuffer out, err;
} TepOutput;

static int redirect_capture(posix_spawn_file_actions_t *actions,
                            FILE **file, int dest) {
    *file = tmpfile();
    if (!*file) return io_failure();
    int fd = fileno(*file);
    // Don't let one redirect invalidate the other if stdio was closed.
    if (fd <= STDERR_FILENO) return EBADF;
    if (fcntl(fd, F_SETFD, FD_CLOEXEC) == -1) return io_failure();
    return posix_spawn_file_actions_adddup2(actions, fd, dest);
}

static int process_run(const unsigned char *program, size_t n, const TepBuffer *args,
                       size_t count, const unsigned char *dir, size_t len,
                       uint64_t *status, TepOutput *capture) {
    if (count > SIZE_MAX / sizeof(char *) - 2) return E2BIG;
    char **argv = calloc(count + 2, sizeof(*argv));
    if (!argv) return ENOMEM;
    char *cwd = NULL;
    FILE *out = NULL, *err = NULL;
    posix_spawn_file_actions_t actions;
    int error = posix_spawn_file_actions_init(&actions);
    if (error) { free(argv); return error; }
    error = terminated(program, n, &argv[0]);
    for (size_t i = 0; i < count && !error; ++i)
        error = terminated(args[i].data, args[i].len, &argv[i+1]);
    if (!error && len) {
        error = terminated(dir, len, &cwd);
        if (!error) error = posix_spawn_file_actions_addchdir_np(&actions, cwd);
    }
    if (!error && capture) error = redirect_capture(&actions, &out, STDOUT_FILENO);
    if (!error && capture) error = redirect_capture(&actions, &err, STDERR_FILENO);
    pid_t child;
    if (!error) error = posix_spawnp(&child, argv[0], &actions, NULL, argv, environ);
    posix_spawn_file_actions_destroy(&actions);
    for (size_t i = 0; i <= count; ++i) free(argv[i]);
    free(argv);
    free(cwd);
    if (!error) {
        int code;
        while (waitpid(child, &code, 0) == -1) {
            if (errno == EINTR) continue;
            error = io_failure();
            break;
        }
        if (!error) {
            if (WIFEXITED(code)) *status = WEXITSTATUS(code);
            else if (WIFSIGNALED(code)) *status = 128u + WTERMSIG(code);
            else error = ECHILD;
        }
    }
    if (!error && capture) {
        if (fseek(out, 0, SEEK_SET) || fseek(err, 0, SEEK_SET)) error = io_failure();
        if (!error) error = read_stream(out, &capture->out);
        if (!error) error = read_stream(err, &capture->err);
    }
    if (out && fclose(out) && !error) error = io_failure();
    if (err && fclose(err) && !error) error = io_failure();
    return error;
}

int tep_rt_process_status(const unsigned char *p, size_t n, const TepBuffer *args,
                          size_t count, const unsigned char *dir, size_t len,
                          uint64_t *status) {
    return process_run(p, n, args, count, dir, len, status, NULL);
}

int tep_rt_process_output(const unsigned char *p, size_t n, const TepBuffer *args,
                          size_t count, const unsigned char *dir, size_t len,
                          TepOutput *capture) {
    tep_rt_buffer(&capture->out, 0, 1);
    tep_rt_buffer(&capture->err, 0, 1);
    int error = process_run(p, n, args, count, dir, len, &capture->status, capture);
    if (error) {
        finish_bytes(&capture->out, 0, error);
        finish_bytes(&capture->err, 0, error);
    }
    return error;
}

int tep_rt_decode_output(const unsigned char *data, size_t n, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 1, n && !tep_rt_append(out, data, n, 1) ? ENOMEM : 0);
}
