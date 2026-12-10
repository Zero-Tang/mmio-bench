use crate::bindings::{
	CS_ARCH_X86, CS_MODE_64, CS_OPT_DETAIL, CS_OPT_MEM, CS_OPT_ON, X86_INS_ADC, X86_INS_ADD, X86_INS_AND, X86_INS_CMP,
	X86_INS_CMPXCHG, X86_INS_CMPXCHG8B, X86_INS_CMPXCHG16B, X86_INS_DEC, X86_INS_INC, X86_INS_MOV, X86_INS_MOVSX, X86_INS_MOVSXD,
	X86_INS_MOVZX, X86_INS_NEG, X86_INS_NOT, X86_INS_OR, X86_INS_SBB, X86_INS_SUB, X86_INS_TEST, X86_INS_XCHG, X86_INS_XOR,
	X86_OP_IMM, X86_OP_MEM, X86_OP_REG, X86_REG_AH, X86_REG_AL, X86_REG_AX, X86_REG_BH, X86_REG_BL, X86_REG_BP, X86_REG_BPL,
	X86_REG_BX, X86_REG_CH, X86_REG_CL, X86_REG_CX, X86_REG_DH, X86_REG_DI, X86_REG_DIL, X86_REG_DL, X86_REG_DX, X86_REG_EAX,
	X86_REG_EBP, X86_REG_EBX, X86_REG_ECX, X86_REG_EDI, X86_REG_EDX, X86_REG_ESI, X86_REG_ESP, X86_REG_R8, X86_REG_R8B, X86_REG_R8D,
	X86_REG_R8W, X86_REG_R9, X86_REG_R9B, X86_REG_R9D, X86_REG_R9W, X86_REG_R10, X86_REG_R10B, X86_REG_R10D, X86_REG_R10W,
	X86_REG_R11, X86_REG_R11B, X86_REG_R11D, X86_REG_R11W, X86_REG_R12, X86_REG_R12B, X86_REG_R12D, X86_REG_R12W, X86_REG_R13,
	X86_REG_R13B, X86_REG_R13D, X86_REG_R13W, X86_REG_R14, X86_REG_R14B, X86_REG_R14D, X86_REG_R14W, X86_REG_R15, X86_REG_R15B,
	X86_REG_R15D, X86_REG_R15W, X86_REG_RAX, X86_REG_RBP, X86_REG_RBX, X86_REG_RCX, X86_REG_RDI, X86_REG_RDX, X86_REG_RSI,
	X86_REG_RSP, X86_REG_SI, X86_REG_SIL, X86_REG_SP, X86_REG_SPL, capstone_bench_set_memory, cs_arch, cs_close, cs_disasm_iter,
	cs_err, cs_insn, cs_malloc, cs_mode, cs_open, cs_opt_mem, cs_option, csh,
};
use common::MmioBenchItem;
use core::mem::MaybeUninit;

static mut HANDLE: csh = 0;
static mut INSTRUCTION: *mut cs_insn = core::ptr::null_mut();

fn check(status: cs_err) -> Result<(), i32>
{
	if status as i32 == 0 { Ok(()) } else { Err(status as i32) }
}

pub fn init() -> Result<(), i32>
{
	let mut memory = MaybeUninit::<cs_opt_mem>::uninit();
	unsafe {
		capstone_bench_set_memory(memory.as_mut_ptr());
		check(cs_option(0, CS_OPT_MEM, memory.as_ptr() as usize))?;
	}

	let mut handle: csh = 0;
	check(unsafe { cs_open(CS_ARCH_X86 as cs_arch, CS_MODE_64 as cs_mode, &mut handle) })?;
	if let Err(error) = check(unsafe { cs_option(handle, CS_OPT_DETAIL, CS_OPT_ON as usize) })
	{
		unsafe { cs_close(&mut handle) };
		return Err(error);
	}

	let instruction = unsafe { cs_malloc(handle) };
	if instruction.is_null()
	{
		unsafe { cs_close(&mut handle) };
		return Err(-1);
	}
	unsafe {
		HANDLE = handle;
		INSTRUCTION = instruction;
	}
	Ok(())
}

fn operand_width(operand: &crate::bindings::cs_x86_op) -> Option<u8>
{
	Some(operand.size)
}

fn is_memory(operand: &crate::bindings::cs_x86_op) -> bool
{
	operand.type_ as u32 == X86_OP_MEM as u32
}

fn register(operand: &crate::bindings::cs_x86_op) -> u32
{
	unsafe { operand.__bindgen_anon_1.reg as u32 }
}

fn is_gp_register(operand: &crate::bindings::cs_x86_op) -> bool
{
	operand.type_ as u32 == X86_OP_REG as u32 && register_index(register(operand)).is_some()
}

fn register_index(reg: u32) -> Option<u32>
{
	match reg
	{
		X86_REG_AL | X86_REG_AX | X86_REG_EAX | X86_REG_RAX => Some(0),
		X86_REG_CL | X86_REG_CX | X86_REG_ECX | X86_REG_RCX => Some(1),
		X86_REG_DL | X86_REG_DX | X86_REG_EDX | X86_REG_RDX => Some(2),
		X86_REG_BL | X86_REG_BX | X86_REG_EBX | X86_REG_RBX => Some(3),
		X86_REG_AH | X86_REG_BH | X86_REG_CH | X86_REG_DH => Some(0),
		X86_REG_SP | X86_REG_ESP | X86_REG_RSP | X86_REG_SPL => Some(4),
		X86_REG_BP | X86_REG_EBP | X86_REG_RBP | X86_REG_BPL => Some(5),
		X86_REG_SI | X86_REG_ESI | X86_REG_RSI | X86_REG_SIL => Some(6),
		X86_REG_DI | X86_REG_EDI | X86_REG_RDI | X86_REG_DIL => Some(7),
		X86_REG_R8 | X86_REG_R8B | X86_REG_R8D | X86_REG_R8W => Some(8),
		X86_REG_R9 | X86_REG_R9B | X86_REG_R9D | X86_REG_R9W => Some(9),
		X86_REG_R10 | X86_REG_R10B | X86_REG_R10D | X86_REG_R10W => Some(10),
		X86_REG_R11 | X86_REG_R11B | X86_REG_R11D | X86_REG_R11W => Some(11),
		X86_REG_R12 | X86_REG_R12B | X86_REG_R12D | X86_REG_R12W => Some(12),
		X86_REG_R13 | X86_REG_R13B | X86_REG_R13D | X86_REG_R13W => Some(13),
		X86_REG_R14 | X86_REG_R14B | X86_REG_R14D | X86_REG_R14W => Some(14),
		X86_REG_R15 | X86_REG_R15B | X86_REG_R15D | X86_REG_R15W => Some(15),
		_ => None,
	}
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

fn immediate_width(instruction: &crate::bindings::cs_x86) -> Option<u8>
{
	Some(instruction.encoding.imm_size)
}

fn mov_form(instruction: &crate::bindings::cs_x86) -> Option<u8>
{
	let operands = &instruction.operands;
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
	if is_memory(&operands[0]) && operands[1].type_ as u32 == X86_OP_IMM as u32
	{
		return match (operand_width(&operands[0])?, immediate_width(instruction)?)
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

fn extension_form(instruction: &crate::bindings::cs_x86, sign_extend: bool) -> Option<u8>
{
	let operands = &instruction.operands;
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

fn binary_base(instruction: u32) -> Option<u8>
{
	match instruction
	{
		X86_INS_ADD => Some(MmioBenchItem::ADD_R8_M8),
		X86_INS_ADC => Some(MmioBenchItem::ADC_R8_M8),
		X86_INS_SUB => Some(MmioBenchItem::SUB_R8_M8),
		X86_INS_SBB => Some(MmioBenchItem::SBB_R8_M8),
		X86_INS_AND => Some(MmioBenchItem::AND_R8_M8),
		X86_INS_OR => Some(MmioBenchItem::OR_R8_M8),
		X86_INS_XOR => Some(MmioBenchItem::XOR_R8_M8),
		X86_INS_CMP => Some(MmioBenchItem::CMP_R8_M8),
		X86_INS_TEST => Some(MmioBenchItem::TEST_R8_M8),
		_ => None,
	}
}

fn binary_form(opcode: u32, instruction: &crate::bindings::cs_x86) -> Option<u8>
{
	let base = binary_base(opcode)?;
	let operands = &instruction.operands;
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
	else if is_memory(&operands[0]) && operands[1].type_ as u32 == X86_OP_IMM as u32
	{
		match (operand_width(&operands[0])?, immediate_width(instruction)?)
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

fn unary_form(opcode: u32, instruction: &crate::bindings::cs_x86) -> Option<u8>
{
	let operand = &instruction.operands[0];
	if !is_memory(operand)
	{
		return None;
	}
	let base = match opcode
	{
		X86_INS_INC => MmioBenchItem::INC_M8,
		X86_INS_DEC => MmioBenchItem::DEC_M8,
		X86_INS_NEG => MmioBenchItem::NEG_M8,
		X86_INS_NOT => MmioBenchItem::NOT_M8,
		_ => return None,
	};
	base.checked_add(width_index(operand_width(operand)?)?)
}

fn classify(opcode: u32, instruction: &crate::bindings::cs_x86) -> Option<u8>
{
	match opcode
	{
		X86_INS_MOV => mov_form(instruction),
		X86_INS_MOVZX => extension_form(instruction, false),
		X86_INS_MOVSX | X86_INS_MOVSXD => extension_form(instruction, true),
		X86_INS_XCHG =>
		{
			let operands = &instruction.operands;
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
		X86_INS_CMPXCHG =>
		{
			let operands = &instruction.operands;
			if !is_memory(&operands[0])
				|| !is_gp_register(&operands[1])
				|| operand_width(&operands[0])? != operand_width(&operands[1])?
			{
				return None;
			}
			MmioBenchItem::CMPXCHG_M8_R8.checked_add(width_index(operand_width(&operands[0])?)?)
		}
		X86_INS_CMPXCHG8B => Some(MmioBenchItem::CMPXCHG8B_M64),
		X86_INS_CMPXCHG16B => Some(MmioBenchItem::CMPXCHG16B_M128),
		X86_INS_ADD | X86_INS_ADC | X86_INS_SUB | X86_INS_SBB | X86_INS_AND | X86_INS_OR | X86_INS_XOR | X86_INS_CMP
		| X86_INS_TEST => binary_form(opcode, instruction),
		X86_INS_INC | X86_INS_DEC | X86_INS_NEG | X86_INS_NOT => unary_form(opcode, instruction),
		_ => None,
	}
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let handle = unsafe { HANDLE };
	let instruction = unsafe { INSTRUCTION };
	if handle == 0 || instruction.is_null()
	{
		return;
	}
	let mut code = bytes.as_ptr();
	let mut size = bytes.len();
	let mut address = item.rip;
	if !unsafe { cs_disasm_iter(handle, &mut code, &mut size, &mut address, instruction) }
	{
		return;
	}
	let instruction = unsafe { &*instruction };
	if instruction.detail.is_null()
	{
		return;
	}
	let detail = unsafe { &*instruction.detail };
	let x86 = unsafe { &detail.__bindgen_anon_1.x86 };
	let opcode = instruction.id;
	let Some(mnemonic) = classify(opcode, x86)
	else
	{
		return;
	};
	item.insn_len = instruction.size as u8;
	item.mnemonic = mnemonic;
	for operand in x86.operands.iter().take(usize::from(x86.op_count))
	{
		if is_gp_register(operand)
		{
			item.op_class = operand.size;
			item.op_index = register_index(register(operand)).unwrap_or(0);
			break;
		}
	}
}
