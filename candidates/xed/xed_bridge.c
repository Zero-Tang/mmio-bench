#include "xed-interface.h"
#include "xed_bindings.h"

static xed_state_t state;
static xed_decoded_inst_t decoded;

static uint8_t register_index(xed_reg_enum_t reg)
{
	switch (reg)
	{
		case XED_REG_AL:
		case XED_REG_AH:
		case XED_REG_AX:
		case XED_REG_EAX:
		case XED_REG_RAX:
			return 0;
		case XED_REG_CL:
		case XED_REG_CH:
		case XED_REG_CX:
		case XED_REG_ECX:
		case XED_REG_RCX:
			return 1;
		case XED_REG_DL:
		case XED_REG_DH:
		case XED_REG_DX:
		case XED_REG_EDX:
		case XED_REG_RDX:
			return 2;
		case XED_REG_BL:
		case XED_REG_BH:
		case XED_REG_BX:
		case XED_REG_EBX:
		case XED_REG_RBX:
			return 3;
		case XED_REG_SPL:
		case XED_REG_SP:
		case XED_REG_ESP:
		case XED_REG_RSP:
			return 4;
		case XED_REG_BPL:
		case XED_REG_BP:
		case XED_REG_EBP:
		case XED_REG_RBP:
			return 5;
		case XED_REG_SIL:
		case XED_REG_SI:
		case XED_REG_ESI:
		case XED_REG_RSI:
			return 6;
		case XED_REG_DIL:
		case XED_REG_DI:
		case XED_REG_EDI:
		case XED_REG_RDI:
			return 7;
		case XED_REG_R8B:
		case XED_REG_R8W:
		case XED_REG_R8D:
		case XED_REG_R8:
			return 8;
		case XED_REG_R9B:
		case XED_REG_R9W:
		case XED_REG_R9D:
		case XED_REG_R9:
			return 9;
		case XED_REG_R10B:
		case XED_REG_R10W:
		case XED_REG_R10D:
		case XED_REG_R10:
			return 10;
		case XED_REG_R11B:
		case XED_REG_R11W:
		case XED_REG_R11D:
		case XED_REG_R11:
			return 11;
		case XED_REG_R12B:
		case XED_REG_R12W:
		case XED_REG_R12D:
		case XED_REG_R12:
			return 12;
		case XED_REG_R13B:
		case XED_REG_R13W:
		case XED_REG_R13D:
		case XED_REG_R13:
			return 13;
		case XED_REG_R14B:
		case XED_REG_R14W:
		case XED_REG_R14D:
		case XED_REG_R14:
			return 14;
		case XED_REG_R15B:
		case XED_REG_R15W:
		case XED_REG_R15D:
		case XED_REG_R15:
			return 15;
		default:
			return UINT8_MAX;
	}
}

static uint32_t instruction_class(xed_iclass_enum_t iclass)
{
	switch (iclass)
	{
		case XED_ICLASS_MOV:
			return XED_BENCH_ICLASS_MOV;
		case XED_ICLASS_MOVZX:
			return XED_BENCH_ICLASS_MOVZX;
		case XED_ICLASS_MOVSX:
			return XED_BENCH_ICLASS_MOVSX;
		case XED_ICLASS_MOVSXD:
			return XED_BENCH_ICLASS_MOVSXD;
		case XED_ICLASS_XCHG:
			return XED_BENCH_ICLASS_XCHG;
		case XED_ICLASS_CMPXCHG:
			return XED_BENCH_ICLASS_CMPXCHG;
		case XED_ICLASS_CMPXCHG8B:
			return XED_BENCH_ICLASS_CMPXCHG8B;
		case XED_ICLASS_CMPXCHG16B:
			return XED_BENCH_ICLASS_CMPXCHG16B;
		case XED_ICLASS_ADD:
			return XED_BENCH_ICLASS_ADD;
		case XED_ICLASS_ADC:
			return XED_BENCH_ICLASS_ADC;
		case XED_ICLASS_SUB:
			return XED_BENCH_ICLASS_SUB;
		case XED_ICLASS_SBB:
			return XED_BENCH_ICLASS_SBB;
		case XED_ICLASS_AND:
			return XED_BENCH_ICLASS_AND;
		case XED_ICLASS_OR:
			return XED_BENCH_ICLASS_OR;
		case XED_ICLASS_XOR:
			return XED_BENCH_ICLASS_XOR;
		case XED_ICLASS_CMP:
			return XED_BENCH_ICLASS_CMP;
		case XED_ICLASS_TEST:
			return XED_BENCH_ICLASS_TEST;
		case XED_ICLASS_INC:
			return XED_BENCH_ICLASS_INC;
		case XED_ICLASS_DEC:
			return XED_BENCH_ICLASS_DEC;
		case XED_ICLASS_NEG:
			return XED_BENCH_ICLASS_NEG;
		case XED_ICLASS_NOT:
			return XED_BENCH_ICLASS_NOT;
		default:
			return XED_BENCH_ICLASS_OTHER;
	}
}

void xed_bench_init(void)
{
	xed_tables_init();
	xed_state_init2(&state, XED_MACHINE_MODE_LONG_64, XED_ADDRESS_WIDTH_64b);
}

int xed_bench_decode(const uint8_t *bytes, uint32_t length, xed_bench_instruction_t *instruction)
{
	if (bytes == 0 || instruction == 0 || length == 0)
	{
		return 0;
	}

	xed_decoded_inst_zero_set_mode(&decoded, &state);
	if (xed_decode(&decoded, bytes, length) != XED_ERROR_NONE)
	{
		return 0;
	}

	instruction->instruction_class = instruction_class(xed_decoded_inst_get_iclass(&decoded));
	instruction->length = xed_decoded_inst_get_length(&decoded);
	instruction->immediate_width = (uint8_t)xed_decoded_inst_get_immediate_width(&decoded);
	instruction->operand_count = (uint8_t)xed_decoded_inst_noperands(&decoded);
	if (instruction->operand_count > XED_BENCH_MAX_OPERANDS)
	{
		instruction->operand_count = XED_BENCH_MAX_OPERANDS;
	}

	for (uint8_t i = 0; i < instruction->operand_count; ++i)
	{
		const xed_operand_t *operand = xed_inst_operand(xed_decoded_inst_inst(&decoded), i);
		xed_operand_enum_t name = xed_operand_name(operand);
		xed_bench_operand_t *result = &instruction->operands[i];
		result->kind = XED_BENCH_OPERAND_OTHER;
		result->width = (uint16_t)xed_decoded_inst_operand_length_bits(&decoded, i);
		result->register_index = UINT8_MAX;

		if (name == XED_OPERAND_MEM0 || name == XED_OPERAND_MEM1)
		{
			result->kind = XED_BENCH_OPERAND_MEMORY;
		}
		else if (name == XED_OPERAND_IMM0 || name == XED_OPERAND_IMM1)
		{
			result->kind = XED_BENCH_OPERAND_IMMEDIATE;
		}
		else if (xed_operand_is_register(name))
		{
			result->kind = XED_BENCH_OPERAND_REGISTER;
			result->register_index = register_index(xed_decoded_inst_get_reg(&decoded, name));
		}
	}
	return 1;
}
