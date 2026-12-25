#include <time.h>
// All names are UTF-16. Use CREATE_NEW for exclusive creation, including
// sibling temporaries for replacement. Never follow a preexisting temp name.
static int random_suffix(wchar_t *name) {
    static const wchar_t digits[] = L"0123456789abcdef";
    unsigned char bytes[16];
    if (BCryptGenRandom(NULL, bytes, sizeof bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG))
        return EIO;
    for (unsigned i = 0; i < sizeof bytes; ++i) {
        name[2 * i] = digits[bytes[i] >> 4];
        name[2 * i + 1] = digits[bytes[i] & 15];
    }
    name[32] = 0;
    return 0;
}

static int win_temp(const unsigned char *prefix, size_t n, int directory, TepBuffer *out) {
    if (n > 32767 || (n && (memchr(prefix, '/', n) || memchr(prefix, '\\', n) ||
                            memchr(prefix, ':', n)))) return EINVAL;
    wchar_t *part;
    int error = wide_path(prefix, n, &part);
    if (error) return error;
    wchar_t *name = malloc(32768 * sizeof(*name));
    if (!name) { free(part); return ENOMEM; }
    DWORD base = GetTempPathW(32768, name);
    size_t end = base + wcslen(part);
    if (!base) error = win_error(GetLastError());
    else if (end + 33 > 32768) error = ENAMETOOLONG;
    else {
        memcpy(name + base, part, (end - base) * sizeof(*name));
        error = random_suffix(name + end);
    }
    free(part);
    if (!error) {
        if (directory) {
            if (!CreateDirectoryW(name, NULL)) error = win_error(GetLastError());
        } else {
            HANDLE file = CreateFileW(name, GENERIC_WRITE, 0, NULL, CREATE_NEW,
                                      FILE_ATTRIBUTE_NORMAL, NULL);
            if (file == INVALID_HANDLE_VALUE) error = win_error(GetLastError());
            else CloseHandle(file);
        }
        if (!error) {
            error = from_wide(name, out);
            if (error) {
                if (directory) RemoveDirectoryW(name);
                else DeleteFileW(name);
            }
        }
    }
    free(name);
    return error;
}

int tep_rt_temp_file(const unsigned char *p, size_t n, TepBuffer *out) {
    return win_temp(p, n, 0, out);
}
int tep_rt_temp_dir_create(const unsigned char *p, size_t n, TepBuffer *out) {
    return win_temp(p, n, 1, out);
}

int tep_rt_write_atomic(const unsigned char *p, size_t n, const unsigned char *bytes, size_t len) {
    if (!n || n > 32767) return EINVAL;
    wchar_t *name;
    int error = wide_path(p, n, &name);
    if (error) return error;
    size_t end = wcslen(name);
    wchar_t *temp = malloc((end + 34) * sizeof(*temp));
    if (!temp) { free(name); return ENOMEM; }
    memcpy(temp, name, end * sizeof(*name));
    temp[end++] = L'.';
    error = random_suffix(temp + end);
    if (!error) {
        HANDLE file = CreateFileW(temp, GENERIC_WRITE, 0, NULL, CREATE_NEW,
                                  FILE_ATTRIBUTE_NORMAL, NULL);
        if (file == INVALID_HANDLE_VALUE) error = win_error(GetLastError());
        else {
            while (len) {
                DWORD amount = len > 1048576 ? 1048576 : (DWORD)len;
                DWORD written;
                if (!WriteFile(file, bytes, amount, &written, NULL)) {
                    error = win_error(GetLastError());
                    break;
                }
                if (!written) { error = EIO; break; }
                bytes += written;
                len -= written;
            }
            if (!CloseHandle(file) && !error) error = win_error(GetLastError());
            if (!error && !MoveFileExW(temp, name, MOVEFILE_REPLACE_EXISTING))
                error = win_error(GetLastError());
            if (error) DeleteFileW(temp);
        }
    }
    free(name);
    free(temp);
    return error;
}

int tep_rt_hard_link(const unsigned char *p, size_t n, const unsigned char *link, size_t m) {
    wchar_t *name, *path;
    int error = wide_path(p, n, &name);
    if (error) return error;
    error = wide_path(link, m, &path);
    if (!error) {
        if (!CreateHardLinkW(path, name, NULL)) error = win_error(GetLastError());
        free(path);
    }
    free(name);
    return error;
}

int tep_rt_local_offset(int64_t secs, int64_t *out) {
    __time64_t t = secs;
    struct tm local;
    if (_localtime64_s(&local, &t) != 0) return EOVERFLOW;
    __time64_t as_utc = _mkgmtime64(&local);
    if (as_utc < 0) return EOVERFLOW;
    *out = as_utc - secs;
    return 0;
}
