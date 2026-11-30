use crate::bindings::{
	_CodeInfo, _DInst, _Operand, DF_NONE, Decode64Bits, I_ADC, I_ADD, I_AND, I_CMP, I_CMPXCHG, I_CMPXCHG8B, I_CMPXCHG16B, I_DEC,
	I_INC, I_MOV, I_MOVSX, I_MOVSXD, I_MOVZX, I_NEG, I_NOT, I_OR, I_SBB, I_SUB, I_TEST, I_XCHG, I_XOR, O_DISP, O_IMM, O_MEM, O_REG,
	O_SMEM, REGS8_BASE, REGS8_REX_BASE, REGS16_BASE, REGS32_BASE, REGS64_BASE, SREGS_BASE, distorm_decompose64,
};
use common::MmioBenchItem;

const MAX_OPERANDS: usize = 4;

fn operand_width(operand: &_Operand) -> Option<u8>
{
	u8::try_from(operand.size / 8).ok()
}

fn is_memory(operand: &_Operand) -> bool
{
	let kind = operand.type_ as u32;
	kind == O_DISP as u32 || kind == O_SMEM as u32 || kind == O_MEM as u32
}

fn is_gp_register(operand: &_Operand) -> bool
{
	operand.type_ as u32 == O_REG as u32 && u32::from(operand.index) < SREGS_BASE as u32
}

fn register_index(index: u8) -> u32
{
	let index = u32::from(index);
	let (base, count) = if index < REGS32_BASE as u32
	{
		(REGS64_BASE as u32, 16)
	}
	else if index < REGS16_BASE as u32
	{
		(REGS32_BASE as u32, 16)
	}
	else if index < REGS8_BASE as u32
	{
		(REGS16_BASE as u32, 16)
	}
	else if index < REGS8_REX_BASE as u32
	{
		(REGS8_BASE as u32, 16)
	}
	else
	{
		(REGS8_REX_BASE as u32, SREGS_BASE as u32 - REGS8_REX_BASE as u32)
	};
	if index < base + count { index - base } else { 0 }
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

fn immediate_width(operand: &_Operand) -> Option<u8>
{
	if operand.type_ as u32 != O_IMM as u32
	{
		return None;
	}
	u8::try_from(operand.size / 8).ok()
}

fn mov_form(operands: &[_Operand; MAX_OPERANDS]) -> Option<u8>
{
	if is_gp_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		return (width == operand_width(&operands[1])?).then(|| width_index(width)).flatten();
	}
	if is_memory(&operands[0]) && is_gp_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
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

fn extension_form(operands: &[_Operand; MAX_OPERANDS], sign_extend: bool) -> Option<u8>
{
	if !is_gp_register(&operands[0]) || !is_memory(&operands[1])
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

fn binary_base(opcode: u16) -> Option<u8>
{
	let opcode = u32::from(opcode);
	if opcode == I_ADD as u32
	{
		Some(MmioBenchItem::ADD_R8_M8)
	}
	else if opcode == I_ADC as u32
	{
		Some(MmioBenchItem::ADC_R8_M8)
	}
	else if opcode == I_SUB as u32
	{
		Some(MmioBenchItem::SUB_R8_M8)
	}
	else if opcode == I_SBB as u32
	{
		Some(MmioBenchItem::SBB_R8_M8)
	}
	else if opcode == I_AND as u32
	{
		Some(MmioBenchItem::AND_R8_M8)
	}
	else if opcode == I_OR as u32
	{
		Some(MmioBenchItem::OR_R8_M8)
	}
	else if opcode == I_XOR as u32
	{
		Some(MmioBenchItem::XOR_R8_M8)
	}
	else if opcode == I_CMP as u32
	{
		Some(MmioBenchItem::CMP_R8_M8)
	}
	else if opcode == I_TEST as u32
	{
		Some(MmioBenchItem::TEST_R8_M8)
	}
	else
	{
		None
	}
}

fn binary_form(opcode: u16, operands: &[_Operand; MAX_OPERANDS]) -> Option<u8>
{
	let base = binary_base(opcode)?;
	let offset = if is_gp_register(&operands[0]) && is_memory(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
		{
			return None;
		}
		width_index(width)?
	}
	else if is_memory(&operands[0]) && is_gp_register(&operands[1])
	{
		let width = operand_width(&operands[0])?;
		if width != operand_width(&operands[1])?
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

fn unary_form(opcode: u16, operands: &[_Operand; MAX_OPERANDS]) -> Option<u8>
{
	if !is_memory(&operands[0])
	{
		return None;
	}
	let base = if opcode as u32 == I_INC as u32
	{
		MmioBenchItem::INC_M8
	}
	else if opcode as u32 == I_DEC as u32
	{
		MmioBenchItem::DEC_M8
	}
	else if opcode as u32 == I_NEG as u32
	{
		MmioBenchItem::NEG_M8
	}
	else if opcode as u32 == I_NOT as u32
	{
		MmioBenchItem::NOT_M8
	}
	else
	{
		return None;
	};
	base.checked_add(width_index(operand_width(&operands[0])?)?)
}

fn classify(instr: &_DInst) -> Option<u8>
{
	if instr.flags == u16::MAX || instr.opsNo == 0
	{
		return None;
	}
	let operands = &instr.ops;
	let opcode = u32::from(instr.opcode);
	if opcode == I_MOV as u32
	{
		return mov_form(operands);
	}
	if opcode == I_MOVZX as u32
	{
		return extension_form(operands, false);
	}
	if opcode == I_MOVSX as u32
	{
		return extension_form(operands, true);
	}
	if opcode == I_MOVSXD as u32
	{
		return extension_form(operands, true);
	}
	if opcode == I_XCHG as u32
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
		let width = operand_width(&operands[register_index])?;
		if width != operand_width(&operands[1 - register_index])?
		{
			return None;
		}
		return MmioBenchItem::XCHG_R8_M8.checked_add(offset + width_index(width)?);
	}
	if opcode == I_CMPXCHG as u32
	{
		if !is_memory(&operands[0]) || !is_gp_register(&operands[1]) || operand_width(&operands[0])? != operand_width(&operands[1])?
		{
			return None;
		}
		return MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(operand_width(&operands[0])?)?);
	}
	if opcode == I_CMPXCHG8B as u32 && is_memory(&operands[0]) && operand_width(&operands[0])? == 8
	{
		return Some(MmioBenchItem::CMPXCHG8B_M64);
	}
	if opcode == I_CMPXCHG16B as u32 && is_memory(&operands[0]) && operand_width(&operands[0])? == 16
	{
		return Some(MmioBenchItem::CMPXCHG16B_M128);
	}
	if binary_base(instr.opcode).is_some()
	{
		return binary_form(instr.opcode, operands);
	}
	unary_form(instr.opcode, operands)
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let mut code_info = _CodeInfo {
		codeOffset: item.rip,
		addrMask: u64::MAX,
		nextOffset: 0,
		code: bytes.as_ptr(),
		codeLen: bytes.len() as i32,
		dt: Decode64Bits,
		features: DF_NONE,
	};
	let mut instruction: _DInst = unsafe { core::mem::zeroed() };
	let mut used_instructions = 0;
	unsafe { distorm_decompose64(&mut code_info, &mut instruction, 1, &mut used_instructions) };
	if used_instructions == 0
	{
		return;
	}
	let Some(mnemonic) = classify(&instruction)
	else
	{
		return;
	};
	item.insn_len = instruction.size;
	item.mnemonic = mnemonic;
	for operand in instruction.ops.iter().take(usize::from(instruction.opsNo).min(MAX_OPERANDS))
	{
		if is_gp_register(operand)
		{
			item.op_class = (operand.size / 8) as u8;
			item.op_index = register_index(operand.index);
			break;
		}
	}
}
