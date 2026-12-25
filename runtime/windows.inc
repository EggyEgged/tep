// Win32 uses UTF-16 for filesystem, process and environment calls. Conversion
// boundaries reject invalid sequences and embedded NULs, never use the ACP.
static int win_error(DWORD error) {
    switch (error) {
        case ERROR_FILE_NOT_FOUND:
        case ERROR_PATH_NOT_FOUND:
        case ERROR_ENVVAR_NOT_FOUND: return ENOENT;
        case ERROR_FILE_EXISTS:
        case ERROR_ALREADY_EXISTS: return EEXIST;
        case ERROR_INVALID_NAME:
        case ERROR_INVALID_PARAMETER: return EINVAL;
        case ERROR_ACCESS_DENIED:
        case ERROR_SHARING_VIOLATION: return EACCES;
        case ERROR_DISK_FULL: return ENOSPC;
        case ERROR_NOT_ENOUGH_MEMORY: return ENOMEM;
        case ERROR_DIR_NOT_EMPTY: return ENOTEMPTY;
        case ERROR_BROKEN_PIPE: return EPIPE;
        case ERROR_FILENAME_EXCED_RANGE: return ENAMETOOLONG;
        default: return EIO;
    }
}

static int from_wide(const wchar_t *w, TepBuffer *out) {
    tep_rt_buffer(out, 0, 1);
    int bytes = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, w, -1, NULL, 0, NULL, NULL);
    if (!bytes) return EILSEQ;
    if (!grow(out, bytes, 1)) return ENOMEM;
    if (!WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, w, -1, (char *)out->data, bytes, NULL, NULL))
        return finish_bytes(out, 1, EILSEQ);
    out->len = bytes - 1;
    return 0;
}

static int push_wide(TepBuffer *out, const wchar_t *name) {
    TepBuffer item;
    int error = from_wide(name, &item);
    if (error) return error;
    if (tep_rt_append(out, &item, 1, sizeof item)) return 0;
    tep_rt_free(item.data);
    return ENOMEM;
}

void tep_rt_set_args(int count, char **values) {
    // Use the native Unicode command line instead of lossy CRT argv.
    (void)count;
    (void)values;
}

int tep_rt_args(TepBuffer *out) {
    int argc;
    wchar_t **argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!argv) return win_error(GetLastError());
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    int error = 0;
    for (int i = 0; !error && i < argc; ++i) error = push_wide(out, argv[i]);
    LocalFree(argv);
    return finish_names(out, error);
}

int tep_rt_var(const unsigned char *p, size_t n, TepBuffer *out) {
    if (!n || memchr(p, '=', n)) return EINVAL;
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    wchar_t *value = malloc(32768 * sizeof(*value));
    if (!value) { free(name); return ENOMEM; }
    SetLastError(ERROR_SUCCESS);
    DWORD count = GetEnvironmentVariableW(name, value, 32768);
    if (!count && GetLastError() != ERROR_SUCCESS) error = win_error(GetLastError());
    else if (count >= 32768) error = EOVERFLOW;
    else {
        value[count] = 0;
        error = from_wide(value, out);
    }
    free(value);
    free(name);
    return error;
}

int tep_rt_vars(TepBuffer *out) {
    wchar_t *vars = GetEnvironmentStringsW();
    if (!vars) return win_error(GetLastError());
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    int error = 0;
    for (wchar_t *v = vars; *v && !error; v += wcslen(v) + 1) error = push_wide(out, v);
    FreeEnvironmentStringsW(vars);
    return finish_names(out, error);
}

static int win_path(int kind, TepBuffer *out) {
    wchar_t *name = malloc(32768 * sizeof(*name));
    if (!name) return ENOMEM;
    DWORD size = kind == 0 ? GetCurrentDirectoryW(32768, name) :
                 kind == 1 ? GetTempPathW(32768, name) :
                             GetModuleFileNameW(NULL, name, 32768);
    int error = !size ? win_error(GetLastError()) : size >= 32768 ? ENAMETOOLONG :
                     from_wide(name, out);
    free(name);
    return error;
}
int tep_rt_current_dir(TepBuffer *out) { return win_path(0, out); }
int tep_rt_temp_dir(TepBuffer *out) { return win_path(1, out); }
int tep_rt_executable(TepBuffer *out) { return win_path(2, out); }

static int win_path_op(const unsigned char *p, size_t n, int (*op)(const wchar_t *)) {
    wchar_t *name;
    int err = wide_path(p, n, &name);
    if (err) return err;
    if (op(name)) err = io_failure();
    free(name);
    return err;
}
int tep_rt_create_dir(const unsigned char *p, size_t n) { return win_path_op(p, n, _wmkdir); }
int tep_rt_remove_dir(const unsigned char *p, size_t n) { return win_path_op(p, n, _wrmdir); }
int tep_rt_remove_file(const unsigned char *p, size_t n) { return win_path_op(p, n, _wunlink); }
int tep_rt_set_current_dir(const unsigned char *p, size_t n) { return win_path_op(p, n, _wchdir); }

int tep_rt_rename(const unsigned char *a, size_t n, const unsigned char *b, size_t m) {
    wchar_t *from, *to;
    int error = wide_path(a, n, &from);
    if (error) return error;
    error = wide_path(b, m, &to);
    if (!error) {
        if (!MoveFileExW(from, to, MOVEFILE_REPLACE_EXISTING)) error = win_error(GetLastError());
        free(to);
    }
    free(from);
    return error;
}

int tep_rt_read_dir(const unsigned char *p, size_t n, TepBuffer *out) {
    if (!n || n > 32764) return EINVAL;
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    wchar_t *pattern = realloc(name, (n + 3) * sizeof(*name));
    if (!pattern) { free(name); return ENOMEM; }
    size_t end = wcslen(pattern);
    if (pattern[end - 1] != L'/' && pattern[end - 1] != L'\\') pattern[end++] = L'\\';
    pattern[end++] = L'*';
    pattern[end] = 0;
    WIN32_FIND_DATAW entry;
    HANDLE dir = FindFirstFileW(pattern, &entry);
    DWORD last = GetLastError();
    free(pattern);
    tep_rt_buffer(out, 0, sizeof(TepBuffer));
    if (dir == INVALID_HANDLE_VALUE) return last == ERROR_FILE_NOT_FOUND ? 0 : win_error(last);
    do {
        if (wcscmp(entry.cFileName, L".") && wcscmp(entry.cFileName, L".."))
            error = push_wide(out, entry.cFileName);
    } while (!error && FindNextFileW(dir, &entry));
    if (!error && GetLastError() != ERROR_NO_MORE_FILES) error = win_error(GetLastError());
    FindClose(dir);
    return finish_names(out, error);
}

static int status_kind(const unsigned char *p, size_t n, int kind, unsigned char *out) {
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    DWORD attributes = GetFileAttributesW(name);
    if (attributes == INVALID_FILE_ATTRIBUTES) {
        error = win_error(GetLastError());
        if (!kind && error == ENOENT) { *out = 0; error = 0; }
    } else {
        int link = !!(attributes & FILE_ATTRIBUTE_REPARSE_POINT);
        int dir = !!(attributes & FILE_ATTRIBUTE_DIRECTORY);
        *out = !kind || (kind == 3 ? link : !link && (kind == 1 ? dir : !dir));
    }
    free(name);
    return error;
}

int tep_rt_is_symlink(const unsigned char *p, size_t n, unsigned char *out) {
    return status_kind(p, n, 3, out);
}

static TepEpoch win_epoch(FILETIME t) {
    uint64_t ticks = ((uint64_t)t.dwHighDateTime << 32) | t.dwLowDateTime;
    return (TepEpoch){(int64_t)(ticks / 10000000) - INT64_C(11644473600), (ticks % 10000000) * 100};
}

int tep_rt_metadata(const unsigned char *p, size_t n, int32_t follow, TepMetadata *out) {
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    HANDLE f = CreateFileW(name, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE |
        FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS |
        (follow ? 0 : FILE_FLAG_OPEN_REPARSE_POINT), NULL);
    if (f == INVALID_HANDLE_VALUE) error = win_error(GetLastError());
    else {
        BY_HANDLE_FILE_INFORMATION info;
        if (!GetFileInformationByHandle(f, &info)) error = win_error(GetLastError());
        else {
            DWORD attr = info.dwFileAttributes;
            TepEpoch modified = win_epoch(info.ftLastWriteTime);
            *out = (TepMetadata){
                ((uint64_t)info.nFileSizeHigh << 32) | info.nFileSizeLow, modified.secs,
                (attr & FILE_ATTRIBUTE_READONLY) ? 0444 : 0666, (uint32_t)modified.nanos,
                (attr & FILE_ATTRIBUTE_REPARSE_POINT) ? 4 : (attr & FILE_ATTRIBUTE_DIRECTORY) ? 2 : 1
            };
        }
        CloseHandle(f);
    }
    free(name);
    return error;
}

int tep_rt_file_size(const unsigned char *p, size_t n, uint64_t *out) {
    TepMetadata info;
    int error = tep_rt_metadata(p, n, 1, &info);
    if (!error) *out = info.size;
    return error;
}

int tep_rt_canonicalize(const unsigned char *p, size_t n, TepBuffer *out) {
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    HANDLE f = CreateFileW(name, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE |
        FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    if (f == INVALID_HANDLE_VALUE) error = win_error(GetLastError());
    else {
        wchar_t *path = malloc(32768 * sizeof(*path));
        if (!path) error = ENOMEM;
        else {
            DWORD len = GetFinalPathNameByHandleW(f, path, 32768, FILE_NAME_NORMALIZED);
            error = !len ? win_error(GetLastError()) :
                    len >= 32768 ? ENAMETOOLONG : from_wide(path, out);
            free(path);
        }
        CloseHandle(f);
    }
    free(name);
    return error;
}

int tep_rt_random_bytes(size_t len, TepBuffer *out) {
    if (len > ULONG_MAX) return EOVERFLOW;
    if (!tep_rt_buffer(out, len, 1)) return ENOMEM;
    if (len && BCryptGenRandom(NULL, out->data, (ULONG)len, BCRYPT_USE_SYSTEM_PREFERRED_RNG))
        return finish_bytes(out, 0, EIO);
    out->len = len;
    return 0;
}

int tep_rt_realtime_epoch(TepEpoch *out) {
    FILETIME now;
    GetSystemTimePreciseAsFileTime(&now);
    *out = win_epoch(now);
    return 0;
}

int tep_rt_realtime(uint64_t *out) {
    TepEpoch now;
    tep_rt_realtime_epoch(&now);
    if (now.secs < 0 || (uint64_t)now.secs > (UINT64_MAX - now.nanos) / 1000000000)
        return EOVERFLOW;
    *out = now.secs * UINT64_C(1000000000) + now.nanos;
    return 0;
}

int tep_rt_monotonic(uint64_t *out) {
    LARGE_INTEGER ticks, freq;
    if (!QueryPerformanceCounter(&ticks) || !QueryPerformanceFrequency(&freq)) return EIO;
    uint64_t seconds = ticks.QuadPart / freq.QuadPart;
    uint64_t ns = (ticks.QuadPart % freq.QuadPart) * UINT64_C(1000000000) / freq.QuadPart;
    if (seconds > (UINT64_MAX - ns) / 1000000000) return EOVERFLOW;
    *out = seconds * UINT64_C(1000000000) + ns;
    return 0;
}

int tep_rt_sleep_ns(uint64_t n) {
    while (n > UINT64_C(1000000000000)) { Sleep(1000000); n -= UINT64_C(1000000000000); }
    Sleep((DWORD)((n + 999999) / 1000000));
    return 0;
}

#include "winfile.inc"
#include "net.inc"
#include "process.inc"

// Use the 64-bit CRT's 16-byte aligned heap only for ordinary allocations.
// Arbitrary explicit alignments are handled separately by _aligned_malloc.
#ifdef __MINGW32__
#include <pthread.h>
#ifndef ESHUTDOWN
#define ESHUTDOWN WSAESHUTDOWN
#endif
static int tep_win_aligned(void **out, size_t align, size_t bytes) {
    if (align > MEMORY_ALLOCATION_ALIGNMENT) return EINVAL;
    *out = malloc(bytes);
    return *out ? 0 : ENOMEM;
}
#define posix_memalign tep_win_aligned
#include "relative_wait.inc"
#include "sync.inc"
#include "thread.inc"
#include "channel.inc"
#include "par.inc"
#include "async.inc"
#include "async_io.inc"
#endif
