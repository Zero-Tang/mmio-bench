use crate::bindings::{
	INSTRUX, ND_CODE_64, ND_DATA_64, ND_INS_ADC, ND_INS_ADD, ND_INS_AND, ND_INS_CMP, ND_INS_CMPXCHG, ND_INS_CMPXCHG8B,
	ND_INS_CMPXCHG16B, ND_INS_DEC, ND_INS_INC, ND_INS_MOV, ND_INS_MOVSX, ND_INS_MOVSXD, ND_INS_MOVZX, ND_INS_NEG, ND_INS_NOT,
	ND_INS_OR, ND_INS_SBB, ND_INS_SUB, ND_INS_TEST, ND_INS_XCHG, ND_INS_XOR, ND_OP_IMM, ND_OP_MEM, ND_OP_REG, ND_REG_GPR, NdDecodeEx,
};
use common::MmioBenchItem;

const MAX_OPERANDS: usize = 10;

fn operand_width(operand: &crate::bindings::ND_OPERAND) -> Option<u8>
{
	u8::try_from(operand.Size).ok()
}

fn is_memory(operand: &crate::bindings::ND_OPERAND) -> bool
{
	operand.Type() as u32 == ND_OP_MEM as u32
}

fn is_gp_register(operand: &crate::bindings::ND_OPERAND) -> bool
{
	operand.Type() as u32 == ND_OP_REG as u32 && unsafe { operand.Info.Register.Type as u32 == ND_REG_GPR as u32 }
}

fn register_index(index: u32) -> u32
{
	if index < 16 { index } else { 0 }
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

fn immediate_width(operand: &crate::bindings::ND_OPERAND) -> Option<u8>
{
	if operand.Type() as u32 != ND_OP_IMM as u32
	{
		return None;
	}
	Some(unsafe { operand.Info.Immediate.RawSize })
}

fn mov_form(operands: &[crate::bindings::ND_OPERAND; MAX_OPERANDS]) -> Option<u8>
{
	if is_gp_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = u8::try_from(unsafe { operands[0].Info.Register.Size }).ok()?;
		return (width == operand_width(&operands[1])?).then(|| width_index(width)).flatten();
	}
	if is_memory(&operands[0]) && is_gp_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != u8::try_from(unsafe { operands[1].Info.Register.Size }).ok()?
		{
			return None;
		}
		return width_index(width).map(|index| MmioBenchItem::MOV_M8_R8 + index);
	}
	if is_memory(&operands[0]) && immediate_width(&operands[1]).is_some()
	{
		return match (operand_width(&operands[0])?, immediate_width(&operands[1])?)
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

fn extension_form(operands: &[crate::bindings::ND_OPERAND; MAX_OPERANDS], sign_extend: bool) -> Option<u8>
{
	if !is_gp_register(&operands[0]) || !is_memory(&operands[1])
	{
		return None;
	}
	let register_width = u8::try_from(unsafe { operands[0].Info.Register.Size }).ok()?;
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

fn binary_base(instruction: u32) -> Option<u8>
{
	if instruction == ND_INS_ADD as u32
	{
		Some(MmioBenchItem::ADD_R8_M8)
	}
	else if instruction == ND_INS_ADC as u32
	{
		Some(MmioBenchItem::ADC_R8_M8)
	}
	else if instruction == ND_INS_SUB as u32
	{
		Some(MmioBenchItem::SUB_R8_M8)
	}
	else if instruction == ND_INS_SBB as u32
	{
		Some(MmioBenchItem::SBB_R8_M8)
	}
	else if instruction == ND_INS_AND as u32
	{
		Some(MmioBenchItem::AND_R8_M8)
	}
	else if instruction == ND_INS_OR as u32
	{
		Some(MmioBenchItem::OR_R8_M8)
	}
	else if instruction == ND_INS_XOR as u32
	{
		Some(MmioBenchItem::XOR_R8_M8)
	}
	else if instruction == ND_INS_CMP as u32
	{
		Some(MmioBenchItem::CMP_R8_M8)
	}
	else if instruction == ND_INS_TEST as u32
	{
		Some(MmioBenchItem::TEST_R8_M8)
	}
	else
	{
		None
	}
}

fn binary_form(instruction: u32, operands: &[crate::bindings::ND_OPERAND; MAX_OPERANDS]) -> Option<u8>
{
	let base = binary_base(instruction)?;
	let offset = if is_gp_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = u8::try_from(unsafe { operands[0].Info.Register.Size }).ok()?;
		if width != operand_width(&operands[1])?
		{
			return None;
		}
		width_index(width)?
	}
	else if is_memory(&operands[0]) && is_gp_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != u8::try_from(unsafe { operands[1].Info.Register.Size }).ok()?
		{
			return None;
		}
		4 + width_index(width)?
	}
	else if is_memory(&operands[0]) && immediate_width(&operands[1]).is_some()
	{
		match (operand_width(&operands[0])?, immediate_width(&operands[1])?)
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

fn unary_form(instruction: u32, operands: &[crate::bindings::ND_OPERAND; MAX_OPERANDS]) -> Option<u8>
{
	if !is_memory(&operands[0])
	{
		return None;
	}
	let base = if instruction == ND_INS_INC as u32
	{
		MmioBenchItem::INC_M8
	}
	else if instruction == ND_INS_DEC as u32
	{
		MmioBenchItem::DEC_M8
	}
	else if instruction == ND_INS_NEG as u32
	{
		MmioBenchItem::NEG_M8
	}
	else if instruction == ND_INS_NOT as u32
	{
		MmioBenchItem::NOT_M8
	}
	else
	{
		return None;
	};
	base.checked_add(width_index(operand_width(&operands[0])?)?)
}

fn classify(instruction: &INSTRUX) -> Option<u8>
{
	if instruction.ExpOperandsCount() == 0
	{
		return None;
	}
	let operands = &instruction.Operands;
	let opcode = instruction.Instruction as u32;
	if opcode == ND_INS_MOV as u32
	{
		return mov_form(operands);
	}
	if opcode == ND_INS_MOVZX as u32
	{
		return extension_form(operands, false);
	}
	if opcode == ND_INS_MOVSX as u32 || opcode == ND_INS_MOVSXD as u32
	{
		return extension_form(operands, true);
	}
	if opcode == ND_INS_XCHG as u32
	{
		let (register_index, offset) = if is_gp_register(&operands[0]) && is_memory(&operands[1])
		{
			(0, 0)
		}
		else if is_memory(&operands[0]) && is_gp_register(&operands[1])
		{
			(1, 4)
		}
		else
		{
			return None;
		};
		let width = u8::try_from(unsafe { operands[register_index].Info.Register.Size }).ok()?;
		if width != operand_width(&operands[1 - register_index])?
		{
			return None;
		}
		return MmioBenchItem::XCHG_R8_M8.checked_add(offset + width_index(width)?);
	}
	if opcode == ND_INS_CMPXCHG as u32
	{
		if !is_memory(&operands[0]) || !is_gp_register(&operands[1])
		{
			return None;
		}
		let width = operand_width(&operands[0])?;
		if width != u8::try_from(unsafe { operands[1].Info.Register.Size }).ok()?
		{
			return None;
		}
		return MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(width)?);
	}
	if opcode == ND_INS_CMPXCHG8B as u32 && is_memory(&operands[0]) && operand_width(&operands[0])? == 8
	{
		return Some(MmioBenchItem::CMPXCHG8B_M64);
	}
	if opcode == ND_INS_CMPXCHG16B as u32 && is_memory(&operands[0]) && operand_width(&operands[0])? == 16
	{
		return Some(MmioBenchItem::CMPXCHG16B_M128);
	}
	if binary_base(opcode).is_some()
	{
		return binary_form(opcode, operands);
	}
	unary_form(opcode, operands)
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let mut instruction: INSTRUX = unsafe { core::mem::zeroed() };
	let status = unsafe { NdDecodeEx(&mut instruction, bytes.as_ptr(), bytes.len() as u64, ND_CODE_64 as u8, ND_DATA_64 as u8) };
	if status >= 0x8000_0000
	{
		return;
	}
	let Some(mnemonic) = classify(&instruction)
	else
	{
		return;
	};
	item.insn_len = instruction.Length;
	item.mnemonic = mnemonic;
	for operand in instruction.Operands.iter().take(usize::from(instruction.ExpOperandsCount()).min(MAX_OPERANDS))
	{
		if is_gp_register(operand)
		{
			item.op_class = u8::try_from(unsafe { operand.Info.Register.Size }).unwrap_or(0);
			item.op_index = register_index(unsafe { operand.Info.Register.Reg });
			break;
		}
	}
}
