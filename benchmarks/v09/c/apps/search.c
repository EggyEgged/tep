#define _GNU_SOURCE
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Literal, case-sensitive search of one UTF-8 text file.
int main(int argc, char **argv) {
    if (argc != 3)
        return 2;
    char *data;
    gsize size;
    if (!g_file_get_contents(argv[2], &data, &size, NULL)) {
        perror("read");
        return 1;
    }
    if (!g_utf8_validate(data, size, NULL)) {
        fputs("invalid UTF-8\n", stderr);
        g_free(data);
        return 1;
    }
    char *cursor = data, *line;
    size_t n = 0;
    while (*cursor && (line = strsep(&cursor, "\n"))) {
        ++n;
        size_t length = strlen(line);
        if (length && line[length - 1] == '\r')
            line[length - 1] = 0;
        if (strstr(line, argv[1]))
            printf("%s:%zu:%s\n", argv[2], n, line);
        if (!cursor)
            break;
    }
    g_free(data);
    return fflush(stdout) != 0;
}
