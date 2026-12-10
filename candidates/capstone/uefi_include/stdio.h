#ifndef MMIO_BENCH_UEFI_STDIO_H
#define MMIO_BENCH_UEFI_STDIO_H
#include <stdarg.h>
#include <stddef.h>
typedef struct _FILE FILE;
/* The build script maps `printf` and `fprintf` to the candidate's own stubs, so these declarations become the ones of capstone_bench_printf and capstone_bench_fprintf. */
int printf(const char *format, ...);
int fprintf(FILE *stream, const char *format, ...);
int snprintf(char *buffer, size_t size, const char *format, ...);
int vsnprintf(char *buffer, size_t size, const char *format, va_list args);
#endif
