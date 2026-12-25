// Preserve the OS pid exposed by Child.id(), but operate only on process
// handles created by this runtime. Duplicate the handle before blocking so
// concurrent cancellation can still terminate a child and reap it safely.
typedef struct WinChild {
    DWORD id;
    HANDLE handle;
    struct WinChild *next;
} WinChild;
static WinChild *children;
static SRWLOCK child_lock = SRWLOCK_INIT;

static int win_child_handle(uint64_t id, HANDLE *out) {
    int err = ECHILD;
    AcquireSRWLockShared(&child_lock);
    for (WinChild *c = children; c; c = c->next) {
        if (c->id != id) continue;
        HANDLE self = GetCurrentProcess();
        err = DuplicateHandle(self, c->handle, self, out, 0, FALSE, DUPLICATE_SAME_ACCESS)
            ? 0 : win_error(GetLastError());
        break;
    }
    ReleaseSRWLockShared(&child_lock);
    return err;
}

int tep_rt_child_wait_timeout(uint64_t id, uint64_t timeout, TepWaitResult *out) {
    *out = (TepWaitResult){0};
    HANDLE h;
    int err = win_child_handle(id, &h);
    if (err) return err;
    for (;;) {
        DWORD chunk = timeout >= INFINITE ? INFINITE - 1 : (DWORD)timeout;
        DWORD result = WaitForSingleObject(h, chunk);
        if (result == WAIT_TIMEOUT) {
            if (timeout <= chunk) break;
            timeout -= chunk;
            continue;
        }
        DWORD code;
        if (result != WAIT_OBJECT_0 || !GetExitCodeProcess(h, &code)) err = win_error(GetLastError());
        else {
            *out = (TepWaitResult){1, code};
            AcquireSRWLockExclusive(&child_lock);
            WinChild **prev = &children;
            while (*prev && (*prev)->id != id) prev = &(*prev)->next;
            if (*prev) {
                WinChild *child = *prev;
                *prev = child->next;
                CloseHandle(child->handle);
                free(child);
            }
            ReleaseSRWLockExclusive(&child_lock);
        }
        break;
    }
    CloseHandle(h);
    return err;
}

int tep_rt_child_wait(uint64_t id, uint64_t *status) {
    TepWaitResult result;
    int err = tep_rt_child_wait_timeout(id, UINT64_MAX, &result);
    if (!err) *status = result.status;
    return err;
}

int tep_rt_child_try_wait(uint64_t id, TepWaitResult *out) {
    return tep_rt_child_wait_timeout(id, 0, out);
}

int tep_rt_child_kill(uint64_t id) {
    HANDLE h;
    int err = win_child_handle(id, &h);
    if (err) return err;
    if (!TerminateProcess(h, 1) && WaitForSingleObject(h, 0) != WAIT_OBJECT_0)
        err = win_error(GetLastError());
    CloseHandle(h);
    return err;
}

// Microsoft CRT argv decoding counts backslashes before a quote in pairs.
// Quote every argument including empty strings, doubling terminal backslashes.
static int win_quote(TepBuffer *line, const unsigned char *data, size_t len) {
    if (len > 32767 || (len && memchr(data, 0, len))) return EINVAL;
    if (line->len && !tep_rt_append(line, " ", 1, 1)) return ENOMEM;
    if (!tep_rt_append(line, "\"", 1, 1)) return ENOMEM;
    for (size_t i = 0; i < len;) {
        size_t start = i;
        while (i < len && data[i] == '\\') ++i;
        size_t slashes = i - start;
        if (i == len || data[i] == '"') slashes = 2 * slashes + (i != len);
        for (size_t j = 0; j < slashes; ++j)
            if (!tep_rt_append(line, "\\", 1, 1)) return ENOMEM;
        if (i < len && !tep_rt_append(line, data + i++, 1, 1)) return ENOMEM;
    }
    if (!tep_rt_append(line, "\"", 1, 1)) return ENOMEM;
    return line->len > 4 * 32767 ? E2BIG : 0;
}

static int win_drain(HANDLE h, TepBuffer *out, size_t limit, int *progress) {
    DWORD available, count;
    if (!PeekNamedPipe(h, NULL, 0, NULL, &available, NULL)) {
        DWORD error = GetLastError();
        return error == ERROR_BROKEN_PIPE ? 0 : win_error(error);
    }
    if (!available) return 0;
    if (available > limit - out->len) return EMSGSIZE;
    unsigned char bytes[8192];
    DWORD amount = available > sizeof(bytes) ? sizeof(bytes) : available;
    if (!ReadFile(h, bytes, amount, &count, NULL)) return win_error(GetLastError());
    *progress = 1;
    return tep_rt_append(out, bytes, count, 1) ? 0 : ENOMEM;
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
                          TepProcessId *out_pid) {
    (void)removed; (void)set_env; (void)stdin_data; (void)stdin_len;
    if (stdin_mode > 1 || rem_count || set_count || clear_env) return ENOTSUP;
    if (!n || memchr(program, '"', n)) return EINVAL;
    TepBuffer line;
    tep_rt_buffer(&line, 0, 1);
    int err = win_quote(&line, program, n);
    for (size_t i = 0; !err && i < count; ++i)
        err = win_quote(&line, args[i].data, args[i].len);
    wchar_t *cmd = NULL, *cwd = NULL;
    if (!err) err = wide_path(line.data, line.len, &cmd);
    if (!err && wcslen(cmd) >= 32767) err = E2BIG;
    if (!err && dir_len) err = wide_path(dir, dir_len, &cwd);
    tep_rt_free(line.data);

    PROCESS_INFORMATION pi = {0};
    STARTUPINFOEXW si = {0};
    si.StartupInfo.cb = sizeof(si);
    si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    SECURITY_ATTRIBUTES attrs = {sizeof(attrs), NULL, TRUE};
    HANDLE stream[3] = {0}, read_end[2] = {0};
    DWORD ids[] = {STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE};
    // Restrict child inheritance to an explicit list of three handles.
    for (int i = 0; !err && i < 3; ++i) {
        if (i && capture) {
            if (!CreatePipe(&read_end[i-1], &stream[i], &attrs, 0) ||
                !SetHandleInformation(read_end[i-1], HANDLE_FLAG_INHERIT, 0))
                err = win_error(GetLastError());
        } else if (!i && stdin_mode) {
            stream[i] = CreateFileW(L"NUL", GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
                                    &attrs, OPEN_EXISTING, 0, NULL);
            if (stream[i] == INVALID_HANDLE_VALUE) err = win_error(GetLastError());
        } else {
            HANDLE self = GetCurrentProcess();
            if (!DuplicateHandle(self, GetStdHandle(ids[i]), self, &stream[i], 0, TRUE,
                                 DUPLICATE_SAME_ACCESS)) err = win_error(GetLastError());
        }
    }
    int initialized = 0;
    if (!err) {
        si.StartupInfo.hStdInput = stream[0];
        si.StartupInfo.hStdOutput = stream[1];
        si.StartupInfo.hStdError = stream[2];
        SIZE_T size = 0;
        InitializeProcThreadAttributeList(NULL, 1, 0, &size);
        si.lpAttributeList = malloc(size);
        if (!si.lpAttributeList) err = ENOMEM;
        else if (!(initialized = InitializeProcThreadAttributeList(si.lpAttributeList, 1, 0, &size)) ||
                 !UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                                            stream, sizeof(stream), NULL, NULL) ||
                 !CreateProcessW(NULL, cmd, NULL, NULL, TRUE, EXTENDED_STARTUPINFO_PRESENT,
                                 NULL, cwd, &si.StartupInfo, &pi)) err = win_error(GetLastError());
    }
    if (initialized) DeleteProcThreadAttributeList(si.lpAttributeList);
    free(si.lpAttributeList);
    free(cmd);
    free(cwd);
    for (int i = 0; i < 3; ++i)
        if (stream[i] && stream[i] != INVALID_HANDLE_VALUE) CloseHandle(stream[i]);
    if (!err) {
        CloseHandle(pi.hThread);
        if (out_pid) {
            WinChild *child = malloc(sizeof(*child));
            if (!child) err = ENOMEM;
            else {
                AcquireSRWLockExclusive(&child_lock);
                *child = (WinChild){pi.dwProcessId, pi.hProcess, children};
                children = child;
                ReleaseSRWLockExclusive(&child_lock);
                *out_pid = pi.dwProcessId;
                pi.hProcess = NULL;
            }
        } else {
            uint64_t start = GetTickCount64();
            int exited = 0;
            while (!err) {
                int progress = 0;
                if (capture) {
                    err = win_drain(read_end[0], &capture->out, max_bytes, &progress);
                    if (!err) err = win_drain(read_end[1], &capture->err, max_bytes, &progress);
                    if (err) break;
                }
                if (exited && !progress) {
                    DWORD code;
                    if (!GetExitCodeProcess(pi.hProcess, &code)) err = win_error(GetLastError());
                    else *status = code;
                    break;
                }
                if (timeout_ms && GetTickCount64() - start >= timeout_ms) { err = ETIMEDOUT; break; }
                DWORD result = WaitForSingleObject(pi.hProcess, progress ? 0 : 1);
                if (result == WAIT_FAILED) err = win_error(GetLastError());
                exited = result == WAIT_OBJECT_0;
            }
        }
        if (pi.hProcess) {
            if (err) {
                TerminateProcess(pi.hProcess, 1);
                WaitForSingleObject(pi.hProcess, INFINITE);
            }
            CloseHandle(pi.hProcess);
        }
    }
    for (int i = 0; i < 2; ++i) if (read_end[i]) CloseHandle(read_end[i]);
    return err;
}
