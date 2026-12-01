#ifndef MMIO_BENCH_UEFI_STDIO_H
#define MMIO_BENCH_UEFI_STDIO_H

#include <stdarg.h>
#include <stddef.h>

typedef struct _iobuf FILE;
typedef void *_locale_t;

FILE *__acrt_iob_func(unsigned index);
int fprintf(FILE *stream, const char *format, ...);
int printf(const char *format, ...);

#define stderr (__acrt_iob_func(2))

#endif
