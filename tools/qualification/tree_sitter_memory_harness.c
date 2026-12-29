/* Gate E Tree-sitter retained-tree peak memory preflight harness.
 * Dynamically loads the pinned Tree-sitter runtime and grammar library,
 * parses every supplied file while retaining trees, and prints the process
 * VmHWM delta as JSON. Preflight measurement only. */
#define _POSIX_C_SOURCE 200809L
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct TSParser TSParser;
typedef struct TSTree TSTree;
typedef struct TSLanguage TSLanguage;

static long hwm_kib(void) {
    FILE *f = fopen("/proc/self/status", "r");
    if (!f) return -1;
    char line[256];
    long value = -1;
    while (fgets(line, sizeof line, f)) {
        if (strncmp(line, "VmHWM:", 6) == 0) {
            char *p = line + 6;
            while (*p == ' ' || *p == '\t') p++;
            value = strtol(p, &p, 10);
            break;
        }
    }
    fclose(f);
    return value;
}

static unsigned char *read_file(const char *path, size_t *length) {
    FILE *f = fopen(path, "rb");
    if (!f) return NULL;
    if (fseek(f, 0, SEEK_END) != 0) { fclose(f); return NULL; }
    long size = ftell(f);
    if (size < 0) { fclose(f); return NULL; }
    rewind(f);
    unsigned char *data = malloc((size_t)size + 1);
    if (!data) { fclose(f); return NULL; }
    size_t got = fread(data, 1, (size_t)size, f);
    fclose(f);
    if (got != (size_t)size) { free(data); return NULL; }
    data[size] = 0;
    *length = (size_t)size;
    return data;
}

int main(int argc, char **argv) {
    if (argc < 5) {
        fprintf(stderr,
            "usage: harness <runtime.so> <grammar.so> <symbol> <file>...\n");
        return 2;
    }
    const char *runtime_path = argv[1];
    const char *grammar_path = argv[2];
    const char *symbol = argv[3];
    void *runtime = dlopen(runtime_path, RTLD_NOW | RTLD_LOCAL);
    if (!runtime) {
        fprintf(stderr, "runtime dlopen: %s\n", dlerror());
        return 3;
    }
    void *grammar = dlopen(grammar_path, RTLD_NOW | RTLD_LOCAL);
    if (!grammar) {
        fprintf(stderr, "grammar dlopen: %s\n", dlerror());
        return 3;
    }
    TSParser *(*parser_new)(void);
    void (*parser_delete)(TSParser *);
    int (*parser_set_language)(TSParser *, const TSLanguage *);
    TSTree *(*parse_string)(TSParser *, TSTree *, const char *, unsigned);
    const TSLanguage *(*grammar_language)(void);
    *(void **)(&parser_new) = dlsym(runtime, "ts_parser_new");
    *(void **)(&parser_delete) = dlsym(runtime, "ts_parser_delete");
    *(void **)(&parser_set_language) = dlsym(runtime, "ts_parser_set_language");
    *(void **)(&parse_string) = dlsym(runtime, "ts_parser_parse_string");
    *(void **)(&grammar_language) = dlsym(grammar, symbol);
    if (!parser_new || !parser_delete || !parser_set_language || !parse_string ||
        !grammar_language) {
        fprintf(stderr, "missing required symbol\n");
        return 4;
    }
    TSParser *parser = parser_new();
    if (!parser || !parser_set_language(parser, grammar_language())) {
        fprintf(stderr, "parser setup failed\n");
        return 5;
    }
    int file_count = argc - 4;
    TSTree **trees = calloc((size_t)file_count, sizeof(TSTree *));
    if (!trees) return 6;
    long baseline = hwm_kib();
    size_t total_bytes = 0;
    for (int i = 4; i < argc; i++) {
        size_t length = 0;
        unsigned char *data = read_file(argv[i], &length);
        if (!data) {
            fprintf(stderr, "read failed: %s\n", argv[i]);
            return 7;
        }
        total_bytes += length;
        trees[i - 4] = parse_string(parser, NULL, (const char *)data, (unsigned)length);
        free(data);
        if (!trees[i - 4]) {
            fprintf(stderr, "parse failed: %s\n", argv[i]);
            return 8;
        }
    }
    long peak = hwm_kib();
    printf("{\"files\":%d,\"bytes\":%zu,\"baseline_hwm_kib\":%ld,"
           "\"peak_hwm_kib\":%ld,\"peak_delta_kib\":%ld,"
           "\"retained_trees_workload\":true}\n",
           file_count, total_bytes, baseline, peak,
           peak >= baseline ? peak - baseline : 0);
    fflush(stdout);
    /* Intentionally leave trees/parser alive until after peak measurement. */
    return 0;
}
