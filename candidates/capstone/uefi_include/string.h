#ifndef MMIO_BENCH_UEFI_STRING_H
#define MMIO_BENCH_UEFI_STRING_H
#include <stddef.h>
/* Implemented by the candidate in Rust. */
void *memcpy(void *destination, const void *source, size_t size);
void *memmove(void *destination, const void *source, size_t size);
void *memset(void *destination, int value, size_t size);
int memcmp(const void *left, const void *right, size_t size);
size_t strlen(const char *string);
int strcmp(const char *left, const char *right);
int strncmp(const char *left, const char *right, size_t size);
char *strcpy(char *destination, const char *source);
char *strncpy(char *destination, const char *source, size_t size);
char *strcat(char *destination, const char *source);
char *strncat(char *destination, const char *source, size_t size);
char *strchr(const char *string, int value);
char *strrchr(const char *string, int value);
#endif
