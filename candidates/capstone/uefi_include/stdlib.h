#ifndef MMIO_BENCH_UEFI_STDLIB_H
#define MMIO_BENCH_UEFI_STDLIB_H
#include <stddef.h>
/* Only declared; the allocator indirection of Capstone is overridden with CS_OPT_MEM before use. */
void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *ptr, size_t size);
void free(void *ptr);
void abort(void);
#endif
