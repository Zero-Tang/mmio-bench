#include <stdarg.h>
#include <capstone/capstone.h>

extern void *capstone_bench_malloc(size_t size);
extern void *capstone_bench_calloc(size_t count, size_t size);
extern void *capstone_bench_realloc(void *ptr, size_t size);
extern void capstone_bench_free(void *ptr);

static int capstone_bench_vsnprintf(char *str, size_t size, const char *format, va_list args)
{
	(void)format;
	(void)args;
	if (size)
	{
		str[0] = '\0';
	}
	return 0;
}

void capstone_bench_set_memory(cs_opt_mem *memory)
{
	memory->malloc = capstone_bench_malloc;
	memory->calloc = capstone_bench_calloc;
	memory->realloc = capstone_bench_realloc;
	memory->free = capstone_bench_free;
	memory->vsnprintf = capstone_bench_vsnprintf;
}

