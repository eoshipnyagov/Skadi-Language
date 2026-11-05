/* Standard C + OS monotonic timer. Same parser, buckets and insertion sort. */
#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <inttypes.h>
#include <string.h>
#include <stdbool.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <time.h>
#endif

typedef struct {
    int32_t id;
    int32_t count;
    int64_t total;
    int32_t maximum;
} Source;

static int64_t now_ns(void) {
#ifdef _WIN32
    LARGE_INTEGER counter, frequency;
    QueryPerformanceCounter(&counter);
    QueryPerformanceFrequency(&frequency);
    return (counter.QuadPart / frequency.QuadPart) * INT64_C(1000000000)
        + (counter.QuadPart % frequency.QuadPart) * INT64_C(1000000000) / frequency.QuadPart;
#else
    struct timespec value;
    clock_gettime(CLOCK_MONOTONIC, &value);
    return (int64_t)value.tv_sec * INT64_C(1000000000) + value.tv_nsec;
#endif
}

static int digit(char c) {
    return c >= '0' && c <= '9' ? c - '0' : -1;
}
static bool ranks_before(Source left, Source right) {
    return left.count > right.count || (left.count == right.count && left.id < right.id);
}

static void analyze(const char *data, size_t length, int minimum_level) {
    int64_t started_at = now_ns();
    Source *sources = calloc(4096, sizeof(*sources));
    Source *ranked = malloc(4096 * sizeof(*ranked));
    if (!sources || !ranked) {
        free(sources);
        free(ranked);
        puts("error=memory");
        return;
    }
    for (int id = 0; id < 4096; ++id) {
        sources[id].id = id;
    }
    int32_t levels[4] = {0}, fields[4] = {0};
    int field = 0;
    bool has_digit = false, valid = true, nonempty = false;
    size_t line_length = 0;
    int32_t accepted = 0, rejected = 0, selected = 0, maximum = 0;
    int64_t total = 0;
    for (size_t offset = 0; offset <= length; offset += 4096) {
        size_t block_length = length - offset < 4096 ? length - offset : 4096;
        char *block = malloc(block_length + 1);
        if (!block) {
            free(sources);
            free(ranked);
            puts("error=memory");
            return;
        }
        memcpy(block, data + offset, block_length);
        block[block_length] = '\0';
        for (size_t index = 0; index < block_length || offset + index == length; ++index) {
            char c = index < block_length ? block[index] : '\n';
            if (c == '\n') {
                if (nonempty) {
                    if (valid && field == 3 && has_digit && fields[0] <= 1000000000
                        && fields[1] < 4096 && fields[2] < 4 && fields[3] <= 1000000) {
                        ++accepted;
                        int level = (int)fields[2];
                        if (level >= minimum_level) {
                            ++selected;
                            ++levels[level];
                            int32_t value = fields[3];
                            total += value;
                            if (value > maximum) {
                                maximum = value;
                            }
                            Source *source = &sources[fields[1]];
                            ++source->count;
                            source->total += value;
                            if (value > source->maximum) {
                                source->maximum = value;
                            }
                        }
                    } else {
                        ++rejected;
                    }
                }
                field = 0;
                memset(fields, 0, sizeof(fields));
                has_digit = false;
                valid = true;
                nonempty = false;
                line_length = 0;
            } else {
                nonempty = true;
                if (++line_length > 512) {
                    valid = false;
                }
                if (valid) {
                    if (c == '|') {
                        if (!has_digit || field >= 3) {
                            valid = false;
                        } else {
                            ++field;
                            has_digit = false;
                        }
                    } else {
                        int number = digit(c);
                        if (number < 0 || fields[field] > 100000000) {
                            valid = false;
                        } else {
                            fields[field] = fields[field] * 10 + number;
                            has_digit = true;
                        }
                    }
                }
            }
        }
        free(block);
    }
    int count = 0;
    for (int id = 0; id < 4096; ++id) {
        if (sources[id].count > 0) {
            ranked[count++] = sources[id];
        }
    }
    for (int position = 1; position < count; ++position) {
        Source current = ranked[position];
        int previous = position - 1;
        while (previous >= 0 && ranks_before(current, ranked[previous])) {
            ranked[previous + 1] = ranked[previous];
            --previous;
        }
        ranked[previous + 1] = current;
    }
    int64_t kernel_ns = now_ns() - started_at;
    printf("accepted=%" PRId32 "\nrejected=%" PRId32 "\nselected=%" PRId32
           "\ntotal=%" PRId64 "\nmaximum=%" PRId32 "\nsources=%d\n",
           accepted, rejected, selected, total, maximum, count);
    for (int level = 0; level < 4; ++level) {
        printf("level=%d:%" PRId32 "\n", level, levels[level]);
    }
    for (int position = 0; position < count && position < 10; ++position) {
        Source s = ranked[position];
        printf("top=%" PRId32 ":%" PRId32 ":%" PRId64 ":%" PRId32 "\n",
               s.id, s.count, s.total, s.maximum);
    }
    printf("kernel_ns=%" PRId64 "\n", kernel_ns);
    free(ranked);
    free(sources);
}

int main(int argc, char **argv) {
    /* Errors are a report protocol, with exit status 0, matching Skadi main. */
    if (argc != 3) {
        puts("error=usage");
        return 0;
    }
    if (strlen(argv[2]) != 1 || digit(argv[2][0]) < 0 || digit(argv[2][0]) > 3) {
        puts("error=level");
        return 0;
    }
    FILE *file = fopen(argv[1], "rb");
    if (!file) {
        puts("error=open");
        return 0;
    }
    if (fseek(file, 0, SEEK_END) != 0) {
        fclose(file);
        puts("error=read");
        return 0;
    }
    long length = ftell(file);
    if (length < 0 || fseek(file, 0, SEEK_SET) != 0) {
        fclose(file);
        puts("error=read");
        return 0;
    }
    char *data = malloc((size_t)length + 1);
    if (!data) {
        fclose(file);
        puts("error=memory");
        return 0;
    }
    if (fread(data, 1, (size_t)length, file) != (size_t)length) {
        fclose(file);
        free(data);
        puts("error=read");
        return 0;
    }
    data[length] = '\0';
    if (fclose(file) != 0) {
        free(data);
        puts("error=close");
        return 0;
    }
    if (length > 268435456) {
        free(data);
        puts("error=size");
        return 0;
    }
    /* NUL is outside the ASCII input contract; Text uses a NUL terminator. */
    analyze(data, strlen(data), digit(argv[2][0]));
    free(data);
    return 0;
}
