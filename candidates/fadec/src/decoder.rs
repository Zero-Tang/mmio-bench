use crate::bindings::{FD_OT_IMM, FD_OT_MEM, FD_OT_MEMBCST, FD_OT_REG, FD_RT_GPH, FD_RT_GPL, FdInstr, fd_decode};
use common::MmioBenchItem;

fn operand_type(instr: &FdInstr, index: usize) -> u32
{
	instr.operands[index].type_ as u32
}

fn operand_size(instr: &FdInstr, index: usize) -> u8
{
	let size = instr.operands[index].size;
	if size == 0 { 0 } else { 1 << (size - 1) }
}

fn is_memory(instr: &FdInstr, index: usize) -> bool
{
	let kind = operand_type(instr, index);
	kind == FD_OT_MEM as u32 || kind == FD_OT_MEMBCST as u32
}

fn is_gp_register(instr: &FdInstr, index: usize) -> bool
{
	if operand_type(instr, index) != FD_OT_REG as u32
	{
		return false;
	}
	let kind = instr.operands[index].misc as u32;
	kind == FD_RT_GPL as u32 || kind == FD_RT_GPH as u32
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

fn opcode_offset(bytes: &[u8]) -> usize
{
	bytes
		.iter()
		.position(|byte| !matches!(byte, 0xf0 | 0xf2 | 0xf3 | 0x2e | 0x36 | 0x3e | 0x26 | 0x64 | 0x65 | 0x66 | 0x67 | 0x40..=0x4f))
		.unwrap_or(bytes.len())
}

fn has_rex_w(bytes: &[u8]) -> bool
{
	for &byte in bytes
	{
		if matches!(byte, 0x40..=0x4f)
		{
			if byte & 0x08 != 0
			{
				return true;
			}
		}
		else if !matches!(byte, 0xf0 | 0xf2 | 0xf3 | 0x2e | 0x36 | 0x3e | 0x26 | 0x64 | 0x65 | 0x66 | 0x67)
		{
			break;
		}
	}
	false
}

fn immediate_width(instr: &FdInstr, index: usize, bytes: &[u8]) -> u8
{
	let width = operand_size(instr, index);
	if operand_type(instr, index) != FD_OT_IMM as u32 || !is_memory(instr, 0) || operand_size(instr, 0) != 8
	{
		return width;
	}
	match bytes.get(opcode_offset(bytes))
	{
		Some(0x83) => 1,
		Some(0x81 | 0xc7 | 0xf7) => 4,
		_ => width,
	}
}

fn mov_form(instr: &FdInstr, bytes: &[u8]) -> Option<u8>
{
	if is_gp_register(instr, 0) && is_memory(instr, 1)
	{
		let width = operand_size(instr, 0);
		return (width == operand_size(instr, 1)).then(|| width_index(width)).flatten();
	}
	if is_memory(instr, 0) && is_gp_register(instr, 1)
	{
		let width = operand_size(instr, 0);
		if width != operand_size(instr, 1)
		{
			return None;
		}
		return width_index(width).map(|index| MmioBenchItem::MOV_M8_R8 + index);
	}
	if is_memory(instr, 0) && operand_type(instr, 1) == FD_OT_IMM as u32
	{
		return match (operand_size(instr, 0), immediate_width(instr, 1, bytes))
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

fn extension_form(instr: &FdInstr, sign_extend: bool) -> Option<u8>
{
	if !is_gp_register(instr, 0) || !is_memory(instr, 1)
	{
		return None;
	}
	let reg_width = operand_size(instr, 0);
	let mem_width = operand_size(instr, 1);
	if sign_extend && reg_width == 8 && mem_width == 4
	{
		return Some(MmioBenchItem::MOVSXD_R64_M32);
	}
	let base = if sign_extend { MmioBenchItem::MOVSX_R16_M8 } else { MmioBenchItem::MOVZX_R16_M8 };
	let offset = match (reg_width, mem_width)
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

fn binary_group(instr: &FdInstr) -> Option<u8>
{
	let kind = instr.type_ as u32;
	match kind
	{
		kind if kind == crate::bindings::FDI_ADD as u32 => Some(MmioBenchItem::ADD_R8_M8),
		kind if kind == crate::bindings::FDI_ADC as u32 => Some(MmioBenchItem::ADC_R8_M8),
		kind if kind == crate::bindings::FDI_SUB as u32 => Some(MmioBenchItem::SUB_R8_M8),
		kind if kind == crate::bindings::FDI_SBB as u32 => Some(MmioBenchItem::SBB_R8_M8),
		kind if kind == crate::bindings::FDI_AND as u32 => Some(MmioBenchItem::AND_R8_M8),
		kind if kind == crate::bindings::FDI_OR as u32 => Some(MmioBenchItem::OR_R8_M8),
		kind if kind == crate::bindings::FDI_XOR as u32 => Some(MmioBenchItem::XOR_R8_M8),
		kind if kind == crate::bindings::FDI_CMP as u32 => Some(MmioBenchItem::CMP_R8_M8),
		kind if kind == crate::bindings::FDI_TEST as u32 => Some(MmioBenchItem::TEST_R8_M8),
		_ => None,
	}
}

fn binary_form(instr: &FdInstr, bytes: &[u8]) -> Option<u8>
{
	let base = binary_group(instr)?;
	let offset = if is_gp_register(instr, 0) && is_memory(instr, 1)
	{
		let width = operand_size(instr, 0);
		if width != operand_size(instr, 1)
		{
			return None;
		}
		width_index(width)?
	}
	else if is_memory(instr, 0) && is_gp_register(instr, 1)
	{
		let width = operand_size(instr, 0);
		if width != operand_size(instr, 1)
		{
			return None;
		}
		4 + width_index(width)?
	}
	else if is_memory(instr, 0) && operand_type(instr, 1) == FD_OT_IMM as u32
	{
		match (operand_size(instr, 0), immediate_width(instr, 1, bytes))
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

fn unary_form(instr: &FdInstr) -> Option<u8>
{
	if !is_memory(instr, 0)
	{
		return None;
	}
	let base = match instr.type_ as u32
	{
		kind if kind == crate::bindings::FDI_INC as u32 => MmioBenchItem::INC_M8,
		kind if kind == crate::bindings::FDI_DEC as u32 => MmioBenchItem::DEC_M8,
		kind if kind == crate::bindings::FDI_NEG as u32 => MmioBenchItem::NEG_M8,
		kind if kind == crate::bindings::FDI_NOT as u32 => MmioBenchItem::NOT_M8,
		_ => return None,
	};
	base.checked_add(width_index(operand_size(instr, 0))?)
}

fn classify(instr: &FdInstr, bytes: &[u8]) -> Option<u8>
{
	let kind = instr.type_ as u32;
	if kind == crate::bindings::FDI_MOV as u32
	{
		return mov_form(instr, bytes);
	}
	if kind == crate::bindings::FDI_MOVZX as u32
	{
		return extension_form(instr, false);
	}
	if kind == crate::bindings::FDI_MOVSX as u32
	{
		return extension_form(instr, true);
	}
	if kind == crate::bindings::FDI_XCHG as u32
	{
		let (reg_index, offset) = if is_gp_register(instr, 0) && is_memory(instr, 1)
		{
			(0, 0)
		}
		else if is_memory(instr, 0) && is_gp_register(instr, 1)
		{
			(1, 4)
		}
		else
		{
			return None;
		};
		let width = operand_size(instr, reg_index);
		if width != operand_size(instr, 1 - reg_index)
		{
			return None;
		}
		return MmioBenchItem::XCHG_R8_M8.checked_add(offset + width_index(width)?);
	}
	if kind == crate::bindings::FDI_CMPXCHG as u32
	{
		if !is_memory(instr, 0) || !is_gp_register(instr, 1) || operand_size(instr, 0) != operand_size(instr, 1)
		{
			return None;
		}
		return MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(operand_size(instr, 0))?);
	}
	if kind == crate::bindings::FDI_CMPXCHGD as u32 && is_memory(instr, 0)
	{
		return Some(if has_rex_w(bytes) { MmioBenchItem::CMPXCHG16B_M128 } else { MmioBenchItem::CMPXCHG8B_M64 });
	}
	if binary_group(instr).is_some()
	{
		return binary_form(instr, bytes);
	}
	unary_form(instr)
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let mut instr: FdInstr = unsafe { core::mem::zeroed() };
	let decoded_len = unsafe { fd_decode(bytes.as_ptr(), bytes.len(), i32::from(item.bitness), 0, &mut instr) };
	if decoded_len <= 0
	{
		return;
	}
	let Some(mnemonic) = classify(&instr, bytes)
	else
	{
		return;
	};
	item.insn_len = decoded_len as u8;
	item.mnemonic = mnemonic;
	for index in 0..4
	{
		if is_gp_register(&instr, index)
		{
			item.op_class = operand_size(&instr, index);
			item.op_index = instr.operands[index].reg as u32;
			break;
		}
	}
}
