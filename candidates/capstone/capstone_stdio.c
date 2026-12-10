#include <stdio.h>

int capstone_bench_printf(const char *format, ...)
{
	(void)format;
	return 0;
}

int capstone_bench_fprintf(FILE *stream, const char *format, ...)
{
	(void)stream;
	(void)format;
	return 0;
}

int snprintf(char *buffer, size_t size, const char *format, ...)
{
	(void)format;
	if (size)
	{
		buffer[0] = '\0';
	}
	return 0;
}
