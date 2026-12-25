// Unsafe std.dynamic. Retain one loader reference for the lifetime of the
// tep owner. Input spans are borrowed only during the call.
#ifndef _WIN32
#include <dlfcn.h>
#endif
void *tep_dynamic_open(const unsigned char *path, size_t len) {
    if (!len) return NULL;
#ifdef _WIN32
    wchar_t *name;
    if (wide_path(path, len, &name)) return NULL;
    // Exclude the working directory from implicit DLL lookup. For absolute
    // names, also search beside the requested DLL for its dependencies.
    DWORD flags = LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;
    if ((name[0] == L'\\' && name[1] == L'\\') ||
        (name[1] == L':' && (name[2] == L'/' || name[2] == L'\\')))
        flags |= LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR;
    void *handle = LoadLibraryExW(name, NULL, flags);
#else
    char *name;
    if (terminated(path, len, &name)) return NULL;
    void *handle = dlopen(name, RTLD_NOW | RTLD_LOCAL);
#endif
    free(name);
    return handle;
}

void *tep_dynamic_symbol(void *handle, const unsigned char *name, size_t len) {
    char *symbol;
    if (!handle || !len || terminated(name, len, &symbol)) return NULL;
#ifdef _WIN32
    void *addr = (void *)GetProcAddress((HMODULE)handle, symbol);
#else
    void *addr = dlsym(handle, symbol);
#endif
    free(symbol);
    return addr;
}

void tep_dynamic_close(void *handle) {
#ifdef _WIN32
    FreeLibrary((HMODULE)handle);
#else
    dlclose(handle);
#endif
}
