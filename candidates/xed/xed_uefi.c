#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int __cdecl __stdio_common_vsprintf(unsigned __int64 options, char *buffer, size_t size, const char *format, _locale_t locale, va_list args)
{
	(void)options;
	(void)format;
	(void)locale;
	(void)args;
	if (buffer != NULL && size != 0)
	{
		buffer[0] = '\0';
	}
	return 0;
}

int __cdecl __stdio_common_vfprintf(unsigned __int64 options, FILE *stream, const char *format, _locale_t locale, va_list args)
{
	(void)options;
	(void)stream;
	(void)format;
	(void)locale;
	(void)args;
	return 0;
}

#ifdef MMIO_BENCH_UEFI_FREESTANDING
int fprintf(FILE *stream, const char *format, ...)
{
	va_list args;
	va_start(args, format);
	int result = __stdio_common_vfprintf(0, stream, format, NULL, args);
	va_end(args);
	return result;
}

int printf(const char *format, ...)
{
	va_list args;
	va_start(args, format);
	int result = __stdio_common_vfprintf(0, __acrt_iob_func(1), format, NULL, args);
	va_end(args);
	return result;
}
#endif

FILE *__cdecl __acrt_iob_func(unsigned index)
{
	(void)index;
	return NULL;
}

void __cdecl abort(void)
{
	for (;;)
	{
	}
}

errno_t __cdecl strcat_s(char *destination, size_t destination_size, const char *source)
{
	if (destination == NULL || source == NULL || destination_size == 0)
	{
		return EINVAL;
	}

	size_t destination_length = 0;
	while (destination_length < destination_size && destination[destination_length] != '\0')
	{
		destination_length++;
	}
	if (destination_length == destination_size)
	{
		destination[0] = '\0';
		return ERANGE;
	}

	size_t source_length = 0;
	while (source[source_length] != '\0')
	{
		source_length++;
	}
	if (source_length >= destination_size - destination_length)
	{
		destination[0] = '\0';
		return ERANGE;
	}

	for (size_t index = 0; index <= source_length; index++)
	{
		destination[destination_length + index] = source[index];
	}
	return 0;
}
