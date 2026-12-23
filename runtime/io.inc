// Hosted Linux/POSIX operations. All inputs are borrowed for this call.
// Success transfers out to tep. On error, release partial results here.
#include <dirent.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

static int io_failure(void) { return errno ? errno : EIO; }

static int terminated(const unsigned char *s, size_t n, char **name) {
    if (n == SIZE_MAX || (n && memchr(s, 0, n))) return EINVAL;
    *name = malloc(n + 1);
    if (!*name) return ENOMEM;
    if (n) memcpy(*name, s, n);
    (*name)[n] = 0;
    return 0;
}

static int finish_bytes(TepBuffer *out, int text, int error) {
    if (!error && text) {
        size_t i = 0;
        while (i < out->len) {
            if (decode(out->data, out->len, &i) == UINT32_MAX) {
                error = EILSEQ;
                break;
            }
        }
    }
    if (error) {
        tep_rt_free(out->data);
        tep_rt_buffer(out, 0, 1);
    }
    return error;
}

static int read_stream(FILE *stream, TepBuffer *out) {
    unsigned char chunk[8192];
    for (;;) {
        errno = 0;
        size_t n = fread(chunk, 1, sizeof chunk, stream);
        int error = ferror(stream) ? io_failure() : 0;
        if (n && !tep_rt_append(out, chunk, n, 1)) return ENOMEM;
        if (error == EINTR) { clearerr(stream); continue; }
        if (error || feof(stream)) return error;
        if (!n) return EIO;
    }
}

static int read_file(const unsigned char *path, size_t len, TepBuffer *out, int text) {
    tep_rt_buffer(out, 0, 1);
    char *name;
    int error = terminated(path, len, &name);
    if (error) return error;
    FILE *stream = fopen(name, "rb");
    if (!stream) error = io_failure();
    free(name);
    if (!stream) return error;
    error = read_stream(stream, out);
    if (fclose(stream) && !error) error = io_failure();
    return finish_bytes(out, text, error);
}

int tep_rt_read_text(const unsigned char *p, size_t n, TepBuffer *out) {
    return read_file(p, n, out, 1);
}
int tep_rt_read_bytes(const unsigned char *p, size_t n, TepBuffer *out) {
    return read_file(p, n, out, 0);
}
int tep_rt_read_stdin(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 1, read_stream(stdin, out));
}

static int write_all(FILE *s, const unsigned char *data, size_t n) {
    while (n) {
        errno = 0;
        size_t k = fwrite(data, 1, n, s);
        data += k;
        n -= k;
        if (ferror(s)) {
            if (errno == EINTR) { clearerr(s); continue; }
            return io_failure();
        }
        if (!k) return EIO;
    }
    return 0;
}

static int write_file(const unsigned char *p, size_t n, const unsigned char *data,
                      size_t count, const char *mode) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    FILE *stream = fopen(name, mode);
    if (!stream) error = io_failure();
    free(name);
    if (!stream) return error;
    error = write_all(stream, data, count);
    if (fclose(stream) && !error) error = io_failure();
    return error;
}

int tep_rt_write_file(const unsigned char *p, size_t n, const unsigned char *s, size_t len) {
    return write_file(p, n, s, len, "wb");
}
int tep_rt_append_file(const unsigned char *p, size_t n, const unsigned char *s, size_t len) {
    return write_file(p, n, s, len, "ab");
}

int tep_rt_flush(void) { return fflush(stdout) ? io_failure() : 0; }
int tep_rt_write_stdout(const unsigned char *s, size_t n) {
    return write_all(stdout, s, n);
}

int tep_rt_read_line(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    int error = 0;
    for (;;) {
        errno = 0;
        int c = fgetc(stdin);
        if (c == EOF) {
            if (ferror(stdin)) {
                if (errno == EINTR) { clearerr(stdin); continue; }
                error = io_failure();
            } else if (!out->len) error = ENODATA;
            break;
        }
        if (c == '\n') {
            if (out->len && out->data[out->len - 1] == '\r') --out->len;
            break;
        }
        unsigned char b = (unsigned char)c;
        if (!tep_rt_append(out, &b, 1, 1)) { error = ENOMEM; break; }
    }
    return finish_bytes(out, 1, error);
}
int tep_rt_input(const unsigned char *prompt, size_t n, TepBuffer *out) {
    int error = tep_rt_write_stdout(prompt, n);
    if (!error) error = tep_rt_flush();
    return error ? error : tep_rt_read_line(out);
}

static int path_op(const unsigned char *p, size_t n, int (*action)(const char *)) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    if (action(name)) error = io_failure();
    free(name);
    return error;
}
static int create_dir(const char *p) { return mkdir(p, 0777); }
int tep_rt_create_dir(const unsigned char *p, size_t n) { return path_op(p, n, create_dir); }
int tep_rt_remove_dir(const unsigned char *p, size_t n) { return path_op(p, n, rmdir); }
int tep_rt_remove_file(const unsigned char *p, size_t n) { return path_op(p, n, unlink); }

int tep_rt_rename(const unsigned char *a, size_t n, const unsigned char *b, size_t m) {
    char *from, *to;
    int error = terminated(a, n, &from);
    if (error) return error;
    error = terminated(b, m, &to);
    if (!error) {
        if (rename(from, to)) error = io_failure();
        free(to);
    }
    free(from);
    return error;
}
int tep_rt_file_size(const unsigned char *p, size_t n, uint64_t *out) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    struct stat info;
    if (stat(name, &info)) error = io_failure();
    else if (info.st_size < 0) error = EOVERFLOW;
    else *out = (uint64_t)info.st_size;
    free(name);
    return error;
}

static int copy_text(const char *s, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (!tep_rt_append(out, s, strlen(s), 1)) return ENOMEM;
    return finish_bytes(out, 1, 0);
}
static int push_name(TepBuffer *out, const char *name) {
    TepBuffer item;
    int error = copy_text(name, &item);
    if (error) return error;
    if (!tep_rt_append(out, &item, 1, sizeof item)) {
        tep_rt_free(item.data);
        return ENOMEM;
    }
    return 0;
}
static int finish_names(TepBuffer *out, int error) {
    if (error) {
        for (size_t i = 0; i < out->len; ++i)
            tep_rt_free(((TepBuffer *)out->data)[i].data);
        tep_rt_free(out->data);
        tep_rt_buffer(out, 0, sizeof(TepBuffer));
    }
    return error;
}

int tep_rt_read_dir(const unsigned char *p, size_t n, TepBuffer *out) {
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    DIR *dir = opendir(name);
    if (!dir) error = io_failure();
    free(name);
    if (!dir) return error;
    while (!error) {
        errno = 0;
        struct dirent *entry = readdir(dir);
        if (!entry) { error = errno; break; }
        const char *s = entry->d_name;
        if (strcmp(s, ".") && strcmp(s, "..")) error = push_name(out, s);
    }
    if (closedir(dir) && !error) error = io_failure();
    return finish_names(out, error);
}

// The generated main installs this process-lifetime, read-only view once.
// Do not retain pointers into argv in returned tep values.
static int arg_count;
static char **arg_values;
void tep_rt_set_args(int count, char **values) { arg_count = count; arg_values = values; }
int tep_rt_args(TepBuffer *out) {
    if (!arg_values) return ENOSYS;
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    for (int i = 0; i < arg_count; ++i) {
        int error = push_name(out, arg_values[i]);
        if (error) return finish_names(out, error);
    }
    return 0;
}
int tep_rt_var(const unsigned char *p, size_t n, TepBuffer *out) {
    if (!n || memchr(p, '=', n)) return EINVAL;
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    const char *value = getenv(name);
    free(name);
    return value ? copy_text(value, out) : ENOENT;
}
int tep_rt_current_dir(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    for (size_t n = 256; n <= PTRDIFF_MAX; n *= 2) {
        if (!grow(out, n, 1)) return finish_bytes(out, 1, ENOMEM);
        if (getcwd((char *)out->data, out->cap)) {
            out->len = strlen((char *)out->data);
            return finish_bytes(out, 1, 0);
        }
        if (errno != ERANGE) return finish_bytes(out, 1, io_failure());
    }
    return finish_bytes(out, 1, EOVERFLOW);
}
static int clock_ns(clockid_t clock, uint64_t *out) {
    struct timespec ts;
    if (clock_gettime(clock, &ts)) return io_failure();
    if (ts.tv_sec < 0 || (uint64_t)ts.tv_sec > (UINT64_MAX - ts.tv_nsec) / 1000000000)
        return EOVERFLOW;
    *out = (uint64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
    return 0;
}
int tep_rt_monotonic(uint64_t *out) { return clock_ns(CLOCK_MONOTONIC, out); }
int tep_rt_realtime(uint64_t *out) { return clock_ns(CLOCK_REALTIME, out); }
int tep_rt_sleep_ns(uint64_t n) {
    struct timespec t = {(time_t)(n / 1000000000), (long)(n % 1000000000)};
    while (nanosleep(&t, &t) != 0) {
        if (errno != EINTR) return io_failure();
    }
    return 0;
}

static int status_kind(const unsigned char *p, size_t n, int kind, unsigned char *out) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    struct stat info;
    if (lstat(name, &info)) {
        error = io_failure();
        if (!kind && (error == ENOENT || error == ENOTDIR)) {
            *out = 0;
            error = 0;
        }
    } else {
        *out = !kind || (kind == 1 ? S_ISDIR(info.st_mode) : S_ISREG(info.st_mode));
    }
    free(name);
    return error;
}
int tep_rt_exists(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 0, out);
}
int tep_rt_is_dir(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 1, out);
}
int tep_rt_is_file(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 2, out);
}

// Atomic visibility within a directory. No durability or locking guarantee.
int tep_rt_write_atomic(const unsigned char *p, size_t n, const unsigned char *data, size_t len) {
    static const char suffix[] = ".tmp.XXXXXX";
    if (!n || n > SIZE_MAX - sizeof suffix) return EINVAL;
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    char *tmp = malloc(n + sizeof suffix);
    if (!tmp) { free(name); return ENOMEM; }
    memcpy(tmp, name, n);
    memcpy(tmp + n, suffix, sizeof suffix);
    int fd = mkstemp(tmp);
    if (fd < 0) error = io_failure();
    else {
        FILE *s = fdopen(fd, "wb");
        if (!s) {
            error = io_failure();
            close(fd);
        } else {
            error = write_all(s, data, len);
            if (fclose(s) && !error) error = io_failure();
        }
        if (!error && rename(tmp, name)) error = io_failure();
        if (error) unlink(tmp);
    }
    free(tmp);
    free(name);
    return error;
}

#include <locale.h>
#include <math.h>
// Restrict strtod to finite decimal forms accepted by the checked oracle.
// Use a per-call C locale without changing the caller's locale.
int tep_rt_parse_f64(const unsigned char *s, size_t n, double *out) {
    *out = 0;
    if (!n) return 0;
    for (size_t i = 0; i < n; ++i)
        if (!(s[i] >= '0' && s[i] <= '9') && s[i] != '+' && s[i] != '-' &&
            s[i] != '.' && s[i] != 'e' && s[i] != 'E') return 0;
    char *copy;
    if (terminated(s, n, &copy)) return 0;
    locale_t c = newlocale(LC_NUMERIC_MASK, "C", (locale_t)0);
    if (!c) { free(copy); return 0; }
    char *end;
    double number = strtod_l(copy, &end, c);
    int ok = end == copy + n && isfinite(number);
    if (ok) *out = number;
    freelocale(c);
    free(copy);
    return ok;
}

// File owns a single close-on-exec descriptor. No C pointer crosses into tep.
#include <fcntl.h>
static int file_descriptor(const unsigned char *p, size_t n, int flags, uint64_t *out) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    int fd;
    do { fd = open(name, flags | O_CLOEXEC, 0666); } while (fd < 0 && errno == EINTR);
    if (fd < 0) error = io_failure();
    else *out = (uint64_t)fd;
    free(name);
    return error;
}
int tep_rt_open_file(const unsigned char *p, size_t n, uint64_t *out) {
    return file_descriptor(p, n, O_RDONLY, out);
}
int tep_rt_create_file(const unsigned char *p, size_t n, uint64_t *out) {
    return file_descriptor(p, n, O_WRONLY | O_CREAT | O_TRUNC, out);
}
int tep_rt_read_chunk(uint64_t fd, size_t limit, TepBuffer *out) {
    if (!limit || limit > 16777216) return EINVAL;
    if (!tep_rt_buffer(out, limit, 1)) return ENOMEM;
    ssize_t n;
    do { n = read((int)fd, out->data, limit); } while (n < 0 && errno == EINTR);
    if (n < 0) return finish_bytes(out, 0, io_failure());
    out->len = (size_t)n;
    return 0;
}
int tep_rt_write_chunk(uint64_t fd, const unsigned char *data, size_t n, size_t *out) {
    ssize_t wrote;
    do { wrote = write((int)fd, data, n); } while (wrote < 0 && errno == EINTR);
    if (wrote < 0) return io_failure();
    if (n && !wrote) return EIO;
    *out = (size_t)wrote;
    return 0;
}
int tep_rt_seek(uint64_t fd, uint64_t offset) {
    if (offset > INT64_MAX) return EOVERFLOW;
    return lseek((int)fd, (off_t)offset, SEEK_SET) < 0 ? io_failure() : 0;
}

int tep_rt_canonicalize(const unsigned char *p, size_t n, TepBuffer *out) {
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    char *resolved = realpath(name, NULL);
    error = resolved ? copy_text(resolved, out) : io_failure();
    free(resolved);
    free(name);
    return error;
}
int tep_rt_executable(TepBuffer *out) {
    return tep_rt_canonicalize((const unsigned char *)"/proc/self/exe", 14, out);
}
int tep_rt_temp_dir(TepBuffer *out) {
    const char *dir = getenv("TMPDIR");
    return copy_text(dir && *dir ? dir : "/tmp", out);
}
int tep_rt_vars(TepBuffer *out) {
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    for (char **var = environ; var && *var; ++var) {
        int error = push_name(out, *var);
        if (error) return finish_names(out, error);
    }
    return 0;
}
int tep_rt_read_all(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 0, read_stream(stdin, out));
}
