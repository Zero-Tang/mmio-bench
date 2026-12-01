#ifndef MMIO_BENCH_UEFI_ASSERT_H
#define MMIO_BENCH_UEFI_ASSERT_H

#include <stdlib.h>

#define assert(expression) ((expression) ? (void)0 : abort())

#endif
