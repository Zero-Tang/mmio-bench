use crate::bindings::{
	ZYDIS_MACHINE_MODE_LONG_64, ZYDIS_MAX_OPERAND_COUNT, ZYDIS_MNEMONIC_ADC, ZYDIS_MNEMONIC_ADD, ZYDIS_MNEMONIC_AND,
	ZYDIS_MNEMONIC_CMP, ZYDIS_MNEMONIC_CMPXCHG, ZYDIS_MNEMONIC_CMPXCHG8B, ZYDIS_MNEMONIC_CMPXCHG16B, ZYDIS_MNEMONIC_DEC,
	ZYDIS_MNEMONIC_INC, ZYDIS_MNEMONIC_MOV, ZYDIS_MNEMONIC_MOVSX, ZYDIS_MNEMONIC_MOVSXD, ZYDIS_MNEMONIC_MOVZX, ZYDIS_MNEMONIC_NEG,
	ZYDIS_MNEMONIC_NOT, ZYDIS_MNEMONIC_OR, ZYDIS_MNEMONIC_SBB, ZYDIS_MNEMONIC_SUB, ZYDIS_MNEMONIC_TEST, ZYDIS_MNEMONIC_XCHG,
	ZYDIS_MNEMONIC_XOR, ZYDIS_OPERAND_TYPE_IMMEDIATE, ZYDIS_OPERAND_TYPE_MEMORY, ZYDIS_OPERAND_TYPE_REGISTER, ZYDIS_REGCLASS_GPR8,
	ZYDIS_REGCLASS_GPR16, ZYDIS_REGCLASS_GPR32, ZYDIS_REGCLASS_GPR64, ZYDIS_STACK_WIDTH_64, ZydisDecodedInstruction,
	ZydisDecodedOperand, ZydisDecoder, ZydisDecoderDecodeFull, ZydisDecoderInit, ZydisMachineMode, ZydisMnemonic, ZydisRegister,
	ZydisRegisterClass, ZydisRegisterGetClass, ZydisRegisterGetId, ZydisStackWidth,
};
use common::MmioBenchItem;
use core::mem::MaybeUninit;

static mut DECODER: MaybeUninit<ZydisDecoder> = MaybeUninit::uninit();

const OPERAND_COUNT: usize = ZYDIS_MAX_OPERAND_COUNT as usize;

fn zyan_failed(status: u32) -> bool
{
	status & 0x8000_0000 != 0
}

pub fn init() -> Result<(), u32>
{
	let mut decoder: ZydisDecoder = unsafe { core::mem::zeroed() };
	let status = unsafe {
		ZydisDecoderInit(&mut decoder, ZYDIS_MACHINE_MODE_LONG_64 as ZydisMachineMode, ZYDIS_STACK_WIDTH_64 as ZydisStackWidth)
	};
	if zyan_failed(status)
	{
		return Err(status as u32);
	}
	unsafe {
		core::ptr::addr_of_mut!(DECODER).write(MaybeUninit::new(decoder));
	}
	Ok(())
}

fn is_memory(operand: &ZydisDecodedOperand) -> bool
{
	operand.type_ as u32 == ZYDIS_OPERAND_TYPE_MEMORY as u32
}

fn operand_width(operand: &ZydisDecodedOperand) -> Option<u8>
{
	u8::try_from(operand.size / 8).ok()
}

fn register(operand: &ZydisDecodedOperand) -> ZydisRegister
{
	unsafe { operand.__bindgen_anon_1.reg.value }
}

fn is_gp_register(operand: &ZydisDecodedOperand) -> bool
{
	if operand.type_ as u32 != ZYDIS_OPERAND_TYPE_REGISTER as u32
	{
		return false;
	}
	let class: ZydisRegisterClass = unsafe { ZydisRegisterGetClass(register(operand)) };
	class as u32 == ZYDIS_REGCLASS_GPR8 as u32
		|| class as u32 == ZYDIS_REGCLASS_GPR16 as u32
		|| class as u32 == ZYDIS_REGCLASS_GPR32 as u32
		|| class as u32 == ZYDIS_REGCLASS_GPR64 as u32
}

fn immediate_width(operand: &ZydisDecodedOperand) -> Option<u8>
{
	if operand.type_ as u32 != ZYDIS_OPERAND_TYPE_IMMEDIATE as u32
	{
		return None;
	}
	let size = unsafe { operand.__bindgen_anon_1.imm.size };
	u8::try_from(size / 8).ok()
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

fn mov_form(operands: &[ZydisDecodedOperand]) -> Option<u8>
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

fn extension_form(operands: &[ZydisDecodedOperand], sign_extend: bool) -> Option<u8>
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

fn binary_base(mnemonic: ZydisMnemonic) -> Option<u8>
{
	match mnemonic
	{
		ZYDIS_MNEMONIC_ADD => Some(MmioBenchItem::ADD_R8_M8),
		ZYDIS_MNEMONIC_ADC => Some(MmioBenchItem::ADC_R8_M8),
		ZYDIS_MNEMONIC_SUB => Some(MmioBenchItem::SUB_R8_M8),
		ZYDIS_MNEMONIC_SBB => Some(MmioBenchItem::SBB_R8_M8),
		ZYDIS_MNEMONIC_AND => Some(MmioBenchItem::AND_R8_M8),
		ZYDIS_MNEMONIC_OR => Some(MmioBenchItem::OR_R8_M8),
		ZYDIS_MNEMONIC_XOR => Some(MmioBenchItem::XOR_R8_M8),
		ZYDIS_MNEMONIC_CMP => Some(MmioBenchItem::CMP_R8_M8),
		ZYDIS_MNEMONIC_TEST => Some(MmioBenchItem::TEST_R8_M8),
		_ => None,
	}
}

fn binary_form(mnemonic: ZydisMnemonic, operands: &[ZydisDecodedOperand]) -> Option<u8>
{
	let base = binary_base(mnemonic)?;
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

fn unary_form(mnemonic: ZydisMnemonic, operands: &[ZydisDecodedOperand]) -> Option<u8>
{
	if !is_memory(&operands[0])
	{
		return None;
	}
	let base = match mnemonic
	{
		ZYDIS_MNEMONIC_INC => MmioBenchItem::INC_M8,
		ZYDIS_MNEMONIC_DEC => MmioBenchItem::DEC_M8,
		ZYDIS_MNEMONIC_NEG => MmioBenchItem::NEG_M8,
		ZYDIS_MNEMONIC_NOT => MmioBenchItem::NOT_M8,
		_ => return None,
	};
	base.checked_add(width_index(operand_width(&operands[0])?)?)
}

fn classify(instr: &ZydisDecodedInstruction, operands: &[ZydisDecodedOperand]) -> Option<u8>
{
	let mnemonic = instr.mnemonic;
	match mnemonic
	{
		ZYDIS_MNEMONIC_MOV => mov_form(operands),
		ZYDIS_MNEMONIC_MOVZX => extension_form(operands, false),
		ZYDIS_MNEMONIC_MOVSX | ZYDIS_MNEMONIC_MOVSXD => extension_form(operands, true),
		ZYDIS_MNEMONIC_XCHG =>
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
			MmioBenchItem::XCHG_R8_M8.checked_add(offset + width_index(width)?)
		}
		ZYDIS_MNEMONIC_CMPXCHG =>
		{
			if !is_memory(&operands[0])
				|| !is_gp_register(&operands[1])
				|| operand_width(&operands[0])? != operand_width(&operands[1])?
			{
				return None;
			}
			MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(operand_width(&operands[0])?)?)
		}
		ZYDIS_MNEMONIC_CMPXCHG8B if is_memory(&operands[0]) => Some(MmioBenchItem::CMPXCHG8B_M64),
		ZYDIS_MNEMONIC_CMPXCHG16B if is_memory(&operands[0]) => Some(MmioBenchItem::CMPXCHG16B_M128),
		ZYDIS_MNEMONIC_ADD | ZYDIS_MNEMONIC_ADC | ZYDIS_MNEMONIC_SUB | ZYDIS_MNEMONIC_SBB | ZYDIS_MNEMONIC_AND | ZYDIS_MNEMONIC_OR
		| ZYDIS_MNEMONIC_XOR | ZYDIS_MNEMONIC_CMP | ZYDIS_MNEMONIC_TEST => binary_form(mnemonic, operands),
		ZYDIS_MNEMONIC_INC | ZYDIS_MNEMONIC_DEC | ZYDIS_MNEMONIC_NEG | ZYDIS_MNEMONIC_NOT => unary_form(mnemonic, operands),
		_ => None,
	}
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let decoder = unsafe { (&*core::ptr::addr_of!(DECODER)).assume_init_ref() };
	let mut instr: ZydisDecodedInstruction = unsafe { core::mem::zeroed() };
	let mut operands: [ZydisDecodedOperand; OPERAND_COUNT] = unsafe { core::mem::zeroed() };
	let status =
		unsafe { ZydisDecoderDecodeFull(decoder, bytes.as_ptr().cast(), bytes.len() as u64, &mut instr, operands.as_mut_ptr()) };
	if zyan_failed(status)
	{
		return;
	}
	let Some(mnemonic) = classify(&instr, &operands)
	else
	{
		return;
	};
	item.insn_len = instr.length;
	item.mnemonic = mnemonic;
	for operand in operands.iter().take(instr.operand_count_visible as usize)
	{
		if is_gp_register(operand)
		{
			item.op_class = (operand.size / 8) as u8;
			let register_id = unsafe { ZydisRegisterGetId(register(operand)) };
			item.op_index = register_id.max(0) as u32;
			break;
		}
	}
}
