// Hosted stream, filesystem and clock operations. All inputs are borrowed for this call.
// Success transfers out to tep. On error, release partial results here.
#include <limits.h>
#ifdef _WIN32
#include <io.h>
#include <sys/stat.h>
#include <direct.h>
#include <winsock2.h>
#include <ws2tcpip.h>
#include <shellapi.h>
#include <bcrypt.h>
#ifndef ENODATA
#define ENODATA ENOMSG
#endif
#else
#include <dirent.h>
#if defined(__wasi__)
#include <wasi/api.h>
#ifndef ENODATA
#define ENODATA ENOMSG
#endif
#elif defined(__APPLE__)
#include <mach-o/dyld.h>
#include <xlocale.h>
#include <crt_externs.h>
#define environ (*_NSGetEnviron())
#else
#include <sys/random.h>
#endif
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#endif

// Stable predicate IDs cross the compiler/runtime boundary. The numeric
// errno values themselves are native to the selected C library.
int tep_rt_io_is(int code, int kind) {
    switch (kind) {
        case 0: return code == ENOENT;
        case 1: return code == ETIMEDOUT;
        case 2: return code == EAGAIN || code == EWOULDBLOCK;
        case 3: return code == EACCES || code == EPERM
#ifdef ENOTCAPABLE
            || code == ENOTCAPABLE
#endif
            ;
        case 4: return code == EEXIST;
        default: return 0;
    }
}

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
    if (!error && text && !tep_rt_valid_utf8(out->data, out->len)) error = EILSEQ;
    if (error) {
        tep_rt_free(out->data);
        tep_rt_buffer(out, 0, 1);
    }
    return error;
}

// Search raw bytes before validation. A scalar (or CRLF) may span refills.
int tep_rt_line_span(const unsigned char *data, size_t n, size_t *out) {
    const unsigned char *lf = n ? memchr(data, '\n', n) : NULL;
    *out = lf ? (size_t)(lf - data) : n;
    return 0;
}

int tep_rt_decode_output(const unsigned char *data, size_t n, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 1, n && !tep_rt_append(out, data, n, 1) ? ENOMEM : 0);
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

#ifdef _WIN32
static int wide_path(const unsigned char *p, size_t n, wchar_t **out) {
    if (n > INT_MAX || (n && memchr(p, 0, n))) return EINVAL;
    wchar_t *w = malloc((n + 1) * sizeof(*w));
    if (!w) return ENOMEM;
    int count = n ? MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                                        (const char *)p, (int)n, w, (int)n) : 0;
    if (n && !count) { free(w); return EILSEQ; }
    w[count] = 0;
    *out = w;
    return 0;
}

static FILE *open_stream(const char *path, const char *mode) {
    wchar_t *w;
    int err = wide_path((const unsigned char *)path, strlen(path), &w);
    if (err) { errno = err; return NULL; }
    wchar_t m[] = {(wchar_t)mode[0], L'b', L'N', 0};
    FILE *stream = _wfopen(w, m);
    free(w);
    return stream;
}
#else
#define open_stream fopen
#endif

static int read_file(const unsigned char *path, size_t len, TepBuffer *out, int text) {
    tep_rt_buffer(out, 0, 1);
    char *name;
    int error = terminated(path, len, &name);
    if (error) return error;
    FILE *stream = open_stream(name, "rb");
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
    FILE *stream = open_stream(name, mode);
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

#ifndef _WIN32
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

#endif
static int copy_text(const char *s, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    if (!tep_rt_append(out, s, strlen(s), 1)) return ENOMEM;
    return finish_bytes(out, 1, 0);
}
#ifndef _WIN32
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
#endif
static int finish_names(TepBuffer *out, int error) {
    if (error) {
        for (size_t i = 0; i < out->len; ++i)
            tep_rt_free(((TepBuffer *)out->data)[i].data);
        tep_rt_free(out->data);
        tep_rt_buffer(out, 0, sizeof(TepBuffer));
    }
    return error;
}

#ifndef _WIN32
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
#endif
#ifdef _WIN32
static int status_kind(const unsigned char *p, size_t n, int kind, unsigned char *out);
#endif
int tep_rt_exists(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 0, out);
}
int tep_rt_is_dir(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 1, out);
}
int tep_rt_is_file(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 2, out);
}

#ifndef _WIN32
#ifndef __wasi__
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

#endif
#endif
#include <locale.h>
#include <float.h>
#include <math.h>
// Integers up to 2^53 fit exactly in binary64. So do 10^0 through 10^22
// (5^22 fits in the significand). One multiply or divide therefore rounds
// just once. Leave extended evaluation and all boundary cases to libc.
#if FLT_RADIX == 2 && DBL_MANT_DIG == 53 && FLT_EVAL_METHOD == 0
static int short_decimal(const unsigned char *s, size_t n, double *out) {
    static const double power[] = {
        1, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11,
        1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22
    };
    int negative = s[0] == '-';
    size_t i = negative || s[0] == '+';
    size_t start = i;
    uint64_t mantissa = 0;
    while (i < n && (unsigned)(s[i] - '0') < 10)
        mantissa = mantissa * 10 + (s[i++] - '0');
    int scale = 0;
    if (i < n && s[i] == '.') {
        size_t point = ++i;
        while (i < n && (unsigned)(s[i] - '0') < 10)
            mantissa = mantissa * 10 + (s[i++] - '0');
        if (i == start + 1) return 0;
        scale = (int)point - (int)i;
    } else if (i == start) return 0;
    if (i < n && (s[i] == 'e' || s[i] == 'E')) {
        ++i;
        int minus = i < n && s[i] == '-';
        if (i < n && (minus || s[i] == '+')) ++i;
        if (i == n || n - i > 2) return 0;
        int e = 0;
        while (i < n && (unsigned)(s[i] - '0') < 10)
            e = e * 10 + (s[i++] - '0');
        scale += minus ? -e : e;
    }
    if (i != n || scale < -22 || scale > 22 || mantissa > (UINT64_C(1) << 53)) return 0;
    double value = (double)(int64_t)mantissa;
    if (negative) value = -value;
    *out = scale < 0 ? value / power[-scale] : value * power[scale];
    return 1;
}
#endif

// Restrict strtod to finite decimal forms accepted by the checked oracle.
// Use a per-call C locale without changing the caller's locale.
#if defined(__GNUC__)
__attribute__((noinline))
#endif
static int parse_long_decimal(const unsigned char *s, size_t n, double *out) {
    for (size_t i = 0; i < n; ++i)
        if (!(s[i] >= '0' && s[i] <= '9') && s[i] != '+' && s[i] != '-' &&
            s[i] != '.' && s[i] != 'e' && s[i] != 'E') return 0;
    // strtod_l needs a terminator. Keep ordinary decimal fields local;
    // the alphabet check above has already excluded embedded NULs.
    char local[64];
    char *copy = local;
    if (n < sizeof local) {
        memcpy(local, s, n);
        local[n] = 0;
    } else if (terminated(s, n, &copy)) {
        return 0;
    }
#ifdef _WIN32
    _locale_t c = _create_locale(LC_NUMERIC, "C");
#else
    locale_t c = newlocale(LC_NUMERIC_MASK, "C", (locale_t)0);
#endif
    if (!c) {
        if (copy != local) free(copy);
        return 0;
    }
    char *end;
#ifdef _WIN32
    double number = _strtod_l(copy, &end, c);
    _free_locale(c);
#else
    double number = strtod_l(copy, &end, c);
    freelocale(c);
#endif
    int ok = end == copy + n && isfinite(number);
    if (ok) *out = number;
    if (copy != local) free(copy);
    return ok;
}

int tep_rt_parse_f64(const unsigned char *s, size_t n, double *out) {
    *out = 0;
    if (!n) return 0;
#if FLT_RADIX == 2 && DBL_MANT_DIG == 53 && FLT_EVAL_METHOD == 0
    // Even 19 digits of all nines cannot overflow the unsigned accumulator.
    if (n <= 19 && short_decimal(s, n, out)) return 1;
#endif
    return parse_long_decimal(s, n, out);
}

// File owns a single close-on-exec descriptor. No C pointer crosses into tep.
#include <fcntl.h>
static int file_descriptor(const unsigned char *p, size_t n, int flags, uint64_t *out) {
#ifdef _WIN32
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    int fd = _wopen(name, flags | _O_BINARY | _O_NOINHERIT, _S_IREAD | _S_IWRITE);
#else
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    int fd;
    do { fd = open(name, flags | O_CLOEXEC, 0666); } while (fd < 0 && errno == EINTR);
#endif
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
static int check_fd(uint64_t fd, int *out) {
    if (fd == UINT64_MAX || fd > (uint64_t)INT_MAX) return EBADF;
    *out = (int)fd;
    return 0;
}

int tep_rt_read_chunk(uint64_t fd, size_t limit, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    if (!limit || limit > 16777216) return EINVAL;
    if (!grow(out, limit, 1)) return ENOMEM;
    ssize_t n;
    do { n = read(real_fd, out->data, limit); } while (n < 0 && errno == EINTR);
    if (n < 0) return finish_bytes(out, 0, io_failure());
    out->len = (size_t)n;
    return 0;
}
int tep_rt_write_chunk(uint64_t fd, const unsigned char *data, size_t n, size_t *out) {
    *out = 0;
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    ssize_t wrote;
    do { wrote = write(real_fd, data, n); } while (wrote < 0 && errno == EINTR);
    if (wrote < 0) return io_failure();
    if (n && !wrote) return EIO;
    *out = (size_t)wrote;
    return 0;
}
int tep_rt_seek(uint64_t fd, uint64_t offset) {
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    if (offset > INT64_MAX) return EOVERFLOW;
#ifdef _WIN32
    return _lseeki64(real_fd, (int64_t)offset, SEEK_SET) < 0 ? io_failure() : 0;
#else
    return lseek(real_fd, (off_t)offset, SEEK_SET) < 0 ? io_failure() : 0;
#endif
}

#ifndef _WIN32
#ifndef __wasi__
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
#ifdef __APPLE__
    uint32_t size = 0;
    _NSGetExecutablePath(NULL, &size);
    char *name = malloc(size);
    if (!name) return ENOMEM;
    int error = _NSGetExecutablePath(name, &size) ? EIO :
        tep_rt_canonicalize((const unsigned char *)name, strlen(name), out);
    free(name);
    return error;
#else
    return tep_rt_canonicalize((const unsigned char *)"/proc/self/exe", 14, out);
#endif
}
int tep_rt_temp_dir(TepBuffer *out) {
    const char *dir = getenv("TMPDIR");
    return copy_text(dir && *dir ? dir : "/tmp", out);
}
#endif
int tep_rt_vars(TepBuffer *out) {
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    for (char **var = environ; var && *var; ++var) {
        int error = push_name(out, *var);
        if (error) return finish_names(out, error);
    }
    return 0;
}
#endif
int tep_rt_read_all(TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 0, read_stream(stdin, out));
}

int tep_rt_io_err(int32_t kind) {
    switch (kind) {
        case 0: return EMSGSIZE;
        case 1: return EINVAL;
        case 2: return EOVERFLOW;
        case 3: return EBADF;
        case 4: return EILSEQ;
        case 5: return EPIPE;
        default: return EIO;
    }
}

int tep_rt_open_opts(const unsigned char *p, size_t n, uint32_t opts, uint64_t *out) {
    *out = 0;
    unsigned want_read = (opts & 1u) != 0;
    unsigned want_write = (opts & 2u) != 0;
    unsigned want_append = (opts & 4u) != 0;
    unsigned want_create = (opts & 8u) != 0;
    unsigned want_create_new = (opts & 16u) != 0;
    unsigned want_truncate = (opts & 32u) != 0;
    if (opts & ~63u) return EINVAL;
    if (!want_read && !want_write && !want_append) return EINVAL;
    if (want_create_new && !want_write && !want_append) return EINVAL;
    if (want_truncate && !want_write) return EINVAL;
    int flags = 0;
    if (want_read && (want_write || want_append)) flags = O_RDWR;
    else if (want_write || want_append) flags = O_WRONLY;
    else flags = O_RDONLY;
    if (want_append) flags |= O_APPEND;
    if (want_create || want_create_new) flags |= O_CREAT;
    if (want_create_new) flags |= O_EXCL;
    if (want_truncate && !want_create_new) flags |= O_TRUNC;
    return file_descriptor(p, n, flags, out);
}

#ifdef __wasi__
int tep_rt_close(uint64_t fd) {
    if (fd == UINT64_MAX) return 0;
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    return close(real_fd) ? io_failure() : 0;
}
#endif

#ifdef _WIN32
#define fsync _commit
#define fdatasync _commit
#endif
int tep_rt_sync_all(uint64_t fd) {
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    while (fsync(real_fd) != 0) {
        if (errno != EINTR) return io_failure();
    }
    return 0;
}

int tep_rt_sync_data(uint64_t fd) {
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
#ifdef __APPLE__
    // Darwin has no fdatasync. A full sync includes the data guarantee.
    while (fsync(real_fd) != 0) {
#else
    while (fdatasync(real_fd) != 0) {
#endif
        if (errno != EINTR) return io_failure();
    }
    return 0;
}

int tep_rt_set_len(uint64_t fd, uint64_t size) {
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    if (size > (uint64_t)INT64_MAX) return EOVERFLOW;
#ifdef _WIN32
    return _chsize_s(real_fd, (int64_t)size);
#else
    while (ftruncate(real_fd, (off_t)size) != 0) {
        if (errno != EINTR) return io_failure();
    }
    return 0;
#endif
}

int tep_rt_seek_pos(uint64_t fd, uint64_t uoff, int64_t ioff, int32_t whence, uint64_t *out) {
    *out = 0;
    int real_fd;
    int error = check_fd(fd, &real_fd);
    if (error) return error;
    int w;
    int64_t off;
    if (whence == 0) {
        if (uoff > (uint64_t)INT64_MAX) return EOVERFLOW;
        w = SEEK_SET;
        off = (int64_t)uoff;
    } else if (whence == 1) {
        w = SEEK_CUR;
        off = (int64_t)ioff;
    } else if (whence == 2) {
        w = SEEK_END;
        off = (int64_t)ioff;
    } else {
        return EINVAL;
    }
#ifdef _WIN32
    int64_t pos = _lseeki64(real_fd, off, w);
#else
    off_t pos = lseek(real_fd, off, w);
#endif
    if (pos < 0) return io_failure();
    *out = (uint64_t)pos;
    return 0;
}

int tep_rt_write_stderr(const unsigned char *s, size_t n) {
    return write_all(stderr, s, n);
}

int tep_rt_flush_stderr(void) {
    return fflush(stderr) ? io_failure() : 0;
}

static int read_stream_limited(FILE *stream, size_t max_bytes, TepBuffer *out) {
    unsigned char chunk[8192];
    for (;;) {
        size_t rem = max_bytes - out->len;
        size_t want = rem == 0 ? 1 : (rem < sizeof chunk ? rem : sizeof chunk);
        errno = 0;
        size_t n = fread(chunk, 1, want, stream);
        int error = ferror(stream) ? io_failure() : 0;
        if (n) {
            if (n > rem) return EMSGSIZE;
            if (!tep_rt_append(out, chunk, n, 1)) return ENOMEM;
        }
        if (error == EINTR) { clearerr(stream); continue; }
        if (error || feof(stream)) return error;
        if (!n) return EIO;
    }
}

static int read_file_limited(const unsigned char *path, size_t len, size_t max_bytes,
                             TepBuffer *out, int text) {
    tep_rt_buffer(out, 0, 1);
    char *name;
    int error = terminated(path, len, &name);
    if (error) return error;
    FILE *stream = open_stream(name, "rb");
    if (!stream) error = io_failure();
    free(name);
    if (!stream) return error;
    error = read_stream_limited(stream, max_bytes, out);
    if (fclose(stream) && !error) error = io_failure();
    return finish_bytes(out, text, error);
}

int tep_rt_read_text_limited(const unsigned char *p, size_t n, size_t max_bytes, TepBuffer *out) {
    return read_file_limited(p, n, max_bytes, out, 1);
}

int tep_rt_read_bytes_limited(const unsigned char *p, size_t n, size_t max_bytes, TepBuffer *out) {
    return read_file_limited(p, n, max_bytes, out, 0);
}

int tep_rt_read_all_limited(size_t max_bytes, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    return finish_bytes(out, 0, read_stream_limited(stdin, max_bytes, out));
}

int tep_rt_read_line_limited(size_t max_bytes, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    int error = 0;
    for (;;) {
        errno = 0;
        int c = fgetc(stdin);
        if (c == EOF) {
            if (ferror(stdin)) {
                if (errno == EINTR) { clearerr(stdin); continue; }
                error = io_failure();
            } else if (!out->len) {
                error = ENODATA;
            }
            break;
        }
        if (c == '\n') {
            if (out->len && out->data[out->len - 1] == '\r') --out->len;
            break;
        }
        if (out->len >= max_bytes) {
            if (c == '\r') {
                errno = 0;
                int next = fgetc(stdin);
                if (next == '\n') break;
                if (next != EOF) ungetc(next, stdin);
            }
            error = EMSGSIZE;
            break;
        }
        unsigned char b = (unsigned char)c;
        if (!tep_rt_append(out, &b, 1, 1)) { error = ENOMEM; break; }
    }
    return finish_bytes(out, 1, error);
}

// Matches LLVM tuple (u64, i64, u32, u32, u32) in check/host.rs.
typedef struct {
    uint64_t size;
    int64_t modified_secs;
    uint32_t mode;
    uint32_t modified_nanos;
    uint32_t kind;
} TepMetadata;

#ifndef _WIN32
int tep_rt_metadata(const unsigned char *p, size_t n, int32_t follow, TepMetadata *out) {
    *out = (TepMetadata){0};
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    struct stat info;
    int rc = follow ? stat(name, &info) : lstat(name, &info);
    if (rc) error = io_failure();
    else if (info.st_size < 0) error = EOVERFLOW;
    else {
        out->size = (uint64_t)info.st_size;
#ifdef __APPLE__
        struct timespec modified = info.st_mtimespec;
#else
        struct timespec modified = info.st_mtim;
#endif
        out->modified_secs = (int64_t)modified.tv_sec;
        out->modified_nanos = modified.tv_nsec >= 0 && modified.tv_nsec < 1000000000L
            ? (uint32_t)modified.tv_nsec : 0u;
        out->mode = (uint32_t)(info.st_mode & 07777u);
        uint32_t kind = 0;
        if (S_ISREG(info.st_mode)) kind |= 1u;
        if (S_ISDIR(info.st_mode)) kind |= 2u;
        if (S_ISLNK(info.st_mode)) kind |= 4u;
        out->kind = kind;
    }
    free(name);
    return error;
}

#ifndef __wasi__
int tep_rt_set_permissions(const unsigned char *p, size_t n, uint64_t mode) {
    if (mode > 07777u) return EINVAL;
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    if (chmod(name, (mode_t)mode)) error = io_failure();
    free(name);
    return error;
}

#endif
int tep_rt_is_symlink(const unsigned char *p, size_t n, unsigned char *out) {
    *out = 0;
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    struct stat info;
    if (lstat(name, &info)) error = io_failure();
    else *out = S_ISLNK(info.st_mode) ? 1u : 0u;
    free(name);
    return error;
}

int tep_rt_read_link(const unsigned char *p, size_t n, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    char *name;
    int error = terminated(p, n, &name);
    if (error) return error;
    for (size_t cap = 256; cap <= (size_t)PTRDIFF_MAX / 2; cap *= 2) {
        if (!grow(out, cap - out->cap, 1)) { error = ENOMEM; break; }
        ssize_t got = readlink(name, (char *)out->data, out->cap);
        if (got < 0) { error = io_failure(); break; }
        if ((size_t)got < out->cap) {
            out->len = (size_t)got;
            free(name);
            return finish_bytes(out, 1, 0);
        }
    }
    free(name);
    return finish_bytes(out, 1, error ? error : EOVERFLOW);
}

static int link_op(const unsigned char *a, size_t n, const unsigned char *b, size_t m,
                   int (*action)(const char *, const char *)) {
    char *from, *to;
    int error = terminated(a, n, &from);
    if (error) return error;
    error = terminated(b, m, &to);
    if (!error) {
        if (action(from, to)) error = io_failure();
        free(to);
    }
    free(from);
    return error;
}

int tep_rt_symlink(const unsigned char *target, size_t tn,
                   const unsigned char *linkpath, size_t ln) {
    return link_op(target, tn, linkpath, ln, symlink);
}

int tep_rt_hard_link(const unsigned char *target, size_t tn,
                     const unsigned char *linkpath, size_t ln) {
    return link_op(target, tn, linkpath, ln, link);
}

int tep_rt_set_current_dir(const unsigned char *p, size_t n) {
    return path_op(p, n, chdir);
}

#ifndef __wasi__
static int temp_template(const unsigned char *prefix, size_t pn, char **out) {
    if (pn && (memchr(prefix, 0, pn) || memchr(prefix, '/', pn))) return EINVAL;
    const char *dir = getenv("TMPDIR");
    if (!dir || !*dir) dir = "/tmp";
    size_t dn = strlen(dir);
    int need_slash = dn > 0 && dir[dn - 1] != '/';
    if (pn > SIZE_MAX - 7 || dn > SIZE_MAX - pn - 7 - (size_t)need_slash) return ENAMETOOLONG;
    size_t total = dn + (size_t)need_slash + pn + 7;
    char *tmpl = malloc(total);
    if (!tmpl) return ENOMEM;
    memcpy(tmpl, dir, dn);
    size_t pos = dn;
    if (need_slash) tmpl[pos++] = '/';
    if (pn) memcpy(tmpl + pos, prefix, pn);
    pos += pn;
    memcpy(tmpl + pos, "XXXXXX", 7);
    *out = tmpl;
    return 0;
}

int tep_rt_temp_file(const unsigned char *prefix, size_t pn, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    char *tmpl;
    int error = temp_template(prefix, pn, &tmpl);
    if (error) return error;
    int fd = mkstemp(tmpl);
    if (fd < 0) error = io_failure();
    else {
        if (close(fd)) error = io_failure();
        if (!error) error = copy_text(tmpl, out);
        if (error) unlink(tmpl);
    }
    free(tmpl);
    return error ? finish_bytes(out, 1, error) : 0;
}

int tep_rt_temp_dir_create(const unsigned char *prefix, size_t pn, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    char *tmpl;
    int error = temp_template(prefix, pn, &tmpl);
    if (error) return error;
    if (!mkdtemp(tmpl)) error = io_failure();
    else error = copy_text(tmpl, out);
    free(tmpl);
    return error ? finish_bytes(out, 1, error) : 0;
}

#endif
#endif
// Matches LLVM tuple (i64, u64) in check/host.rs.
typedef struct {
    int64_t secs;
    uint64_t nanos;
} TepEpoch;

#ifndef _WIN32
int tep_rt_realtime_epoch(TepEpoch *out) {
    *out = (TepEpoch){0, 0};
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts)) return io_failure();
    out->secs = (int64_t)ts.tv_sec;
    out->nanos = ts.tv_nsec >= 0 ? (uint64_t)ts.tv_nsec : 0u;
    return 0;
}

#ifndef __wasi__
int tep_rt_local_offset(int64_t secs, int64_t *out) {
    *out = 0;
    time_t t = (time_t)secs;
    if ((int64_t)t != secs) return EOVERFLOW;
    struct tm local_tm;
    if (!localtime_r(&t, &local_tm)) return io_failure();
    *out = (int64_t)local_tm.tm_gmtoff;
    return 0;
}

#endif
#if defined(__wasi__) || defined(__APPLE__)
int tep_rt_random_bytes(size_t len, TepBuffer *out) {
    if (!tep_rt_buffer(out, len, 1)) return ENOMEM;
#ifdef __wasi__
    int err = __wasi_random_get(out->data, len);
    if (err) return finish_bytes(out, 0, err);
#else
    arc4random_buf(out->data, len);
#endif
    out->len = len;
    return 0;
}
#else
static int urandom_fill(unsigned char *buf, size_t len) {
    int fd;
    do { fd = open("/dev/urandom", O_RDONLY | O_CLOEXEC); } while (fd < 0 && errno == EINTR);
    if (fd < 0) return io_failure();
    size_t filled = 0;
    int error = 0;
    while (filled < len) {
        ssize_t got = read(fd, buf + filled, len - filled);
        if (got < 0) {
            if (errno == EINTR) continue;
            error = io_failure();
            break;
        }
        if (got == 0) { error = EIO; break; }
        filled += (size_t)got;
    }
    if (close(fd) && !error) error = io_failure();
    return error;
}

int tep_rt_random_bytes(size_t len, TepBuffer *out) {
    if (!tep_rt_buffer(out, len, 1)) return ENOMEM;
    size_t filled = 0;
    int error = 0;
    while (filled < len) {
        ssize_t got = getrandom(out->data + filled, len - filled, 0);
        if (got < 0) {
            if (errno == EINTR) continue;
            if (errno == ENOSYS) {
                error = urandom_fill(out->data + filled, len - filled);
                if (!error) filled = len;
                break;
            }
            error = io_failure();
            break;
        }
        if (got == 0) { error = EIO; break; }
        filled += (size_t)got;
    }
    if (!error) out->len = len;
    return finish_bytes(out, 0, error);
}
#endif
#endif
