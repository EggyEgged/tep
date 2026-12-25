#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <yyjson.h>

int main(int argc, char **argv) {
    if (argc != 3 || strcmp(argv[1], "--compact"))
        return 2;
    yyjson_doc *doc = yyjson_read_file(argv[2], 0, NULL, NULL);
    if (!doc) {
        fputs("invalid JSON or unreadable file\n", stderr);
        return 1;
    }
    size_t length;
    char *out = yyjson_write(doc, 0, &length);
    yyjson_doc_free(doc);
    if (!out)
        return 1;
    int failed = fwrite(out, 1, length, stdout) != length || putchar('\n') == EOF || fflush(stdout);
    free(out);
    return failed;
}
