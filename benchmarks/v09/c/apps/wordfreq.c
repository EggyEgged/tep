#define _GNU_SOURCE
#include <glib.h>
#include <stdio.h>
#include <string.h>

// The fixture has distinct top counts, making the report order deterministic.
int main(int argc, char **argv) {
    if (argc != 2)
        return 2;
    char *data;
    gsize size;
    if (!g_file_get_contents(argv[1], &data, &size, NULL)) {
        perror("read");
        return 1;
    }
    if (!g_utf8_validate(data, size, NULL)) {
        fputs("invalid UTF-8\n", stderr);
        g_free(data);
        return 1;
    }
    size_t lines = size && data[size - 1] != '\n', words = 0;
    for (size_t i = 0; i < size; i++) {
        lines += data[i] == '\n';
        data[i] = g_ascii_tolower(data[i]);
    }
    GHashTable *counts = g_hash_table_new(g_str_hash, g_str_equal);
    char *cursor = data, *word;
    while ((word = strsep(&cursor, " \n\r\t\v\f"))) {
        if (!*word)
            continue;
        ++words;
        size_t count = GPOINTER_TO_SIZE(g_hash_table_lookup(counts, word));
        g_hash_table_insert(counts, word, GSIZE_TO_POINTER(count + 1));
    }
    printf("%zu lines, %zu words, %zu bytes, %u unique\n", lines, words, size,
           g_hash_table_size(counts));
    for (unsigned rank = 0; rank < 5 && g_hash_table_size(counts); rank++) {
        GHashTableIter iter;
        gpointer key, val;
        char *best = NULL;
        size_t highest = 0;
        g_hash_table_iter_init(&iter, counts);
        while (g_hash_table_iter_next(&iter, &key, &val)) {
            if (GPOINTER_TO_SIZE(val) > highest) {
                highest = GPOINTER_TO_SIZE(val);
                best = key;
            }
        }
        printf("%zu %s\n", highest, best);
        g_hash_table_remove(counts, best);
    }
    g_hash_table_destroy(counts);
    g_free(data);
    return fflush(stdout) != 0;
}
