#ifndef MMIO_BENCH_XED_BINDINGS_H
#define MMIO_BENCH_XED_BINDINGS_H

#include <stdint.h>

#define XED_BENCH_MAX_OPERANDS 10

enum
{
	XED_BENCH_OPERAND_OTHER,
	XED_BENCH_OPERAND_REGISTER,
	XED_BENCH_OPERAND_MEMORY,
	XED_BENCH_OPERAND_IMMEDIATE,
};

enum
{
	XED_BENCH_ICLASS_OTHER,
	XED_BENCH_ICLASS_MOV,
	XED_BENCH_ICLASS_MOVZX,
	XED_BENCH_ICLASS_MOVSX,
	XED_BENCH_ICLASS_MOVSXD,
	XED_BENCH_ICLASS_XCHG,
	XED_BENCH_ICLASS_CMPXCHG,
	XED_BENCH_ICLASS_CMPXCHG8B,
	XED_BENCH_ICLASS_CMPXCHG16B,
	XED_BENCH_ICLASS_ADD,
	XED_BENCH_ICLASS_ADC,
	XED_BENCH_ICLASS_SUB,
	XED_BENCH_ICLASS_SBB,
	XED_BENCH_ICLASS_AND,
	XED_BENCH_ICLASS_OR,
	XED_BENCH_ICLASS_XOR,
	XED_BENCH_ICLASS_CMP,
	XED_BENCH_ICLASS_TEST,
	XED_BENCH_ICLASS_INC,
	XED_BENCH_ICLASS_DEC,
	XED_BENCH_ICLASS_NEG,
	XED_BENCH_ICLASS_NOT,
};

typedef struct
{
	uint16_t width;
	uint8_t kind;
	uint8_t register_index;
} xed_bench_operand_t;

typedef struct
{
	uint32_t instruction_class;
	uint8_t length;
	uint8_t operand_count;
	uint8_t immediate_width;
	uint8_t reserved;
	xed_bench_operand_t operands[XED_BENCH_MAX_OPERANDS];
} xed_bench_instruction_t;

void xed_bench_init(void);
int xed_bench_decode(const uint8_t *bytes, uint32_t length, xed_bench_instruction_t *instruction);

#endif
