use crate::bindings::{
	XED_BENCH_ICLASS_ADC, XED_BENCH_ICLASS_ADD, XED_BENCH_ICLASS_AND, XED_BENCH_ICLASS_CMP, XED_BENCH_ICLASS_CMPXCHG,
	XED_BENCH_ICLASS_CMPXCHG8B, XED_BENCH_ICLASS_CMPXCHG16B, XED_BENCH_ICLASS_DEC, XED_BENCH_ICLASS_INC, XED_BENCH_ICLASS_MOV,
	XED_BENCH_ICLASS_MOVSX, XED_BENCH_ICLASS_MOVSXD, XED_BENCH_ICLASS_MOVZX, XED_BENCH_ICLASS_NEG, XED_BENCH_ICLASS_NOT,
	XED_BENCH_ICLASS_OR, XED_BENCH_ICLASS_SBB, XED_BENCH_ICLASS_SUB, XED_BENCH_ICLASS_TEST, XED_BENCH_ICLASS_XCHG,
	XED_BENCH_ICLASS_XOR, XED_BENCH_MAX_OPERANDS, XED_BENCH_OPERAND_IMMEDIATE, XED_BENCH_OPERAND_MEMORY, XED_BENCH_OPERAND_REGISTER,
	xed_bench_decode, xed_bench_init, xed_bench_instruction_t,
};
use common::MmioBenchItem;
use core::mem::MaybeUninit;

const MAX_OPERANDS: usize = XED_BENCH_MAX_OPERANDS as usize;

pub fn init()
{
	unsafe { xed_bench_init() };
}

fn operand_width(operand: &crate::bindings::xed_bench_operand_t) -> Option<u8>
{
	let width = u8::try_from(operand.width / 8).ok()?;
	(operand.width % 8 == 0).then_some(width)
}

fn is_memory(operand: &crate::bindings::xed_bench_operand_t) -> bool
{
	operand.kind == XED_BENCH_OPERAND_MEMORY as u8
}

fn is_register(operand: &crate::bindings::xed_bench_operand_t) -> bool
{
	operand.kind == XED_BENCH_OPERAND_REGISTER as u8 && operand.register_index < 16
}

fn width_index(width: u8) -> Option<u8>
{
	match width
	{
		1 => Some(0),
		2 => Some(1),
		4 => Some(2),
		8 => Some(3),
		_ => None,
	}
}

fn mov_form(instruction: &xed_bench_instruction_t) -> Option<u8>
{
	let operands = &instruction.operands;
	if is_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		return (width == operand_width(&operands[1])?).then(|| width_index(width)).flatten();
	}
	if is_memory(&operands[0]) && is_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
		{
			return None;
		}
		return width_index(width).map(|index| MmioBenchItem::MOV_M8_R8 + index);
	}
	if is_memory(&operands[0]) && operands[1].kind == XED_BENCH_OPERAND_IMMEDIATE as u8
	{
		return match (operand_width(&operands[0])?, instruction.immediate_width)
		{
			(1, 1) => Some(MmioBenchItem::MOV_M8_IMM8),
			(2, 2) => Some(MmioBenchItem::MOV_M16_IMM16),
			(4, 4) => Some(MmioBenchItem::MOV_M32_IMM32),
			(8, 4) => Some(MmioBenchItem::MOV_M64_IMM32),
			_ => None,
		};
	}
	None
}

fn extension_form(instruction: &xed_bench_instruction_t, sign_extend: bool) -> Option<u8>
{
	let operands = &instruction.operands;
	if !is_register(&operands[0]) || !is_memory(&operands[1])
	{
		return None;
	}
	let register_width = operand_width(&operands[0])?;
	let memory_width = operand_width(&operands[1])?;
	if sign_extend && register_width == 8 && memory_width == 4
	{
		return Some(MmioBenchItem::MOVSXD_R64_M32);
	}
	let base = if sign_extend { MmioBenchItem::MOVSX_R16_M8 } else { MmioBenchItem::MOVZX_R16_M8 };
	let offset = match (register_width, memory_width)
	{
		(2, 1) => 0,
		(4, 1) => 1,
		(4, 2) => 2,
		(8, 1) => 3,
		(8, 2) => 4,
		_ => return None,
	};
	base.checked_add(offset)
}

fn binary_base(instruction_class: u32) -> Option<u8>
{
	match instruction_class
	{
		value if value == XED_BENCH_ICLASS_ADD => Some(MmioBenchItem::ADD_R8_M8),
		value if value == XED_BENCH_ICLASS_ADC => Some(MmioBenchItem::ADC_R8_M8),
		value if value == XED_BENCH_ICLASS_SUB => Some(MmioBenchItem::SUB_R8_M8),
		value if value == XED_BENCH_ICLASS_SBB => Some(MmioBenchItem::SBB_R8_M8),
		value if value == XED_BENCH_ICLASS_AND => Some(MmioBenchItem::AND_R8_M8),
		value if value == XED_BENCH_ICLASS_OR => Some(MmioBenchItem::OR_R8_M8),
		value if value == XED_BENCH_ICLASS_XOR => Some(MmioBenchItem::XOR_R8_M8),
		value if value == XED_BENCH_ICLASS_CMP => Some(MmioBenchItem::CMP_R8_M8),
		value if value == XED_BENCH_ICLASS_TEST => Some(MmioBenchItem::TEST_R8_M8),
		_ => None,
	}
}

fn binary_form(instruction: &xed_bench_instruction_t) -> Option<u8>
{
	let base = binary_base(instruction.instruction_class)?;
	let operands = &instruction.operands;
	let offset = if is_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
		{
			return None;
		}
		width_index(width)?
	}
	else if is_memory(&operands[0]) && is_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
		{
			return None;
		}
		4 + width_index(width)?
	}
	else if is_memory(&operands[0]) && operands[1].kind == XED_BENCH_OPERAND_IMMEDIATE as u8
	{
		match (operand_width(&operands[0])?, instruction.immediate_width)
		{
			(1, 1) => 8,
			(2, 1) => 9,
			(2, 2) => 10,
			(4, 1) => 11,
			(4, 4) => 12,
			(8, 1) => 13,
			(8, 4) => 14,
			_ => return None,
		}
	}
	else
	{
		return None;
	};
	base.checked_add(offset)
}

fn unary_form(instruction: &xed_bench_instruction_t) -> Option<u8>
{
	let operand = &instruction.operands[0];
	if !is_memory(operand)
	{
		return None;
	}
	let base = match instruction.instruction_class
	{
		value if value == XED_BENCH_ICLASS_INC => MmioBenchItem::INC_M8,
		value if value == XED_BENCH_ICLASS_DEC => MmioBenchItem::DEC_M8,
		value if value == XED_BENCH_ICLASS_NEG => MmioBenchItem::NEG_M8,
		value if value == XED_BENCH_ICLASS_NOT => MmioBenchItem::NOT_M8,
		_ => return None,
	};
	base.checked_add(width_index(operand_width(operand)?)?)
}

fn classify(instruction: &xed_bench_instruction_t) -> Option<u8>
{
	let operands = &instruction.operands;
	if instruction.operand_count == 0 || instruction.operand_count as usize > MAX_OPERANDS
	{
		return None;
	}
	match instruction.instruction_class
	{
		value if value == XED_BENCH_ICLASS_MOV => mov_form(instruction),
		value if value == XED_BENCH_ICLASS_MOVZX => extension_form(instruction, false),
		value if value == XED_BENCH_ICLASS_MOVSX || value == XED_BENCH_ICLASS_MOVSXD => extension_form(instruction, true),
		value if value == XED_BENCH_ICLASS_XCHG =>
		{
			let (register_index, offset) = if is_register(&operands[0]) && is_memory(&operands[1])
			{
				(0, 0)
			}
			else if is_memory(&operands[0]) && is_register(&operands[1])
			{
				(1, 4)
			}
			else
			{
				return None;
			};
			let width = operand_width(&operands[register_index])?;
			if width != operand_width(&operands[1 - register_index])?
			{
				return None;
			}
			MmioBenchItem::XCHG_R8_M8.checked_add(offset + width_index(width)?)
		}
		value if value == XED_BENCH_ICLASS_CMPXCHG =>
		{
			if !is_memory(&operands[0]) || !is_register(&operands[1]) || operand_width(&operands[0])? != operand_width(&operands[1])?
			{
				return None;
			}
			MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(operand_width(&operands[0])?)?)
		}
		value if value == XED_BENCH_ICLASS_CMPXCHG8B && is_memory(&operands[0]) && operand_width(&operands[0])? == 8 =>
		{
			Some(MmioBenchItem::CMPXCHG8B_M64)
		}
		value if value == XED_BENCH_ICLASS_CMPXCHG16B && is_memory(&operands[0]) && operand_width(&operands[0])? == 16 =>
		{
			Some(MmioBenchItem::CMPXCHG16B_M128)
		}
		value if binary_base(value).is_some() => binary_form(instruction),
		_ => unary_form(instruction),
	}
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let mut instruction = MaybeUninit::<xed_bench_instruction_t>::uninit();
	if unsafe { xed_bench_decode(bytes.as_ptr(), bytes.len() as u32, instruction.as_mut_ptr()) } == 0
	{
		return;
	}
	let instruction = unsafe { instruction.assume_init() };
	let Some(mnemonic) = classify(&instruction)
	else
	{
		return;
	};
	item.insn_len = instruction.length;
	item.mnemonic = mnemonic;
	for operand in instruction.operands.iter().take(usize::from(instruction.operand_count))
	{
		if is_register(operand)
		{
			item.op_class = u8::try_from(operand.width / 8).unwrap_or(0);
			item.op_index = u32::from(operand.register_index);
			break;
		}
	}
}
