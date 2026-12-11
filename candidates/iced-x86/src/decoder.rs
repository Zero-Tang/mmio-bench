use common::MmioBenchItem;
use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind};

#[derive(Clone, Copy)]
enum Operation
{
	Mov,
	Movzx,
	Movsx,
	Movsxd,
	Xchg,
	Cmpxchg,
	Cmpxchg8b,
	Cmpxchg16b,
	Add,
	Adc,
	Sub,
	Sbb,
	And,
	Or,
	Xor,
	Inc,
	Dec,
	Neg,
	Not,
	Cmp,
	Test,
	Unsupported,
}

#[derive(Clone, Copy)]
enum OperandKind
{
	Register
	{
		width: u8,
		index: u32,
	},
	Memory,
	Immediate
	{
		width: u8,
	},
	Other,
}

struct DecodedInstruction
{
	length: u8,
	operation: Operation,
	operands: [OperandKind; 5],
	operand_count: usize,
	memory_width: u8,
}

fn operation(mnemonic: Mnemonic) -> Operation
{
	match mnemonic
	{
		Mnemonic::Mov => Operation::Mov,
		Mnemonic::Movzx => Operation::Movzx,
		Mnemonic::Movsx => Operation::Movsx,
		Mnemonic::Movsxd => Operation::Movsxd,
		Mnemonic::Xchg => Operation::Xchg,
		Mnemonic::Cmpxchg => Operation::Cmpxchg,
		Mnemonic::Cmpxchg8b => Operation::Cmpxchg8b,
		Mnemonic::Cmpxchg16b => Operation::Cmpxchg16b,
		Mnemonic::Add => Operation::Add,
		Mnemonic::Adc => Operation::Adc,
		Mnemonic::Sub => Operation::Sub,
		Mnemonic::Sbb => Operation::Sbb,
		Mnemonic::And => Operation::And,
		Mnemonic::Or => Operation::Or,
		Mnemonic::Xor => Operation::Xor,
		Mnemonic::Inc => Operation::Inc,
		Mnemonic::Dec => Operation::Dec,
		Mnemonic::Neg => Operation::Neg,
		Mnemonic::Not => Operation::Not,
		Mnemonic::Cmp => Operation::Cmp,
		Mnemonic::Test => Operation::Test,
		_ => Operation::Unsupported,
	}
}

fn operand_kind(instruction: &Instruction, index: u32, memory_width: u8) -> OperandKind
{
	match instruction.op_kind(index)
	{
		OpKind::Register =>
		{
			let register = instruction.op_register(index);
			let info = register.info();
			let width = info.size();
			if matches!(width, 1 | 2 | 4 | 8)
			{
				OperandKind::Register { width: width as u8, index: info.number() as u32 }
			}
			else
			{
				OperandKind::Other
			}
		}
		OpKind::Memory => OperandKind::Memory,
		OpKind::Immediate8 | OpKind::Immediate8_2nd | OpKind::Immediate8to16 | OpKind::Immediate8to32 | OpKind::Immediate8to64 =>
		{
			OperandKind::Immediate { width: 1 }
		}
		OpKind::Immediate16 => OperandKind::Immediate { width: 2 },
		OpKind::Immediate32 | OpKind::Immediate32to64 => OperandKind::Immediate { width: 4 },
		OpKind::Immediate64 => OperandKind::Immediate { width: 8 },
		_ if memory_width != 0 => OperandKind::Memory,
		_ => OperandKind::Other,
	}
}

fn decode_instruction(bitness: u8, bytes: &[u8]) -> Option<DecodedInstruction>
{
	if !matches!(bitness, 16 | 32 | 64)
	{
		return None;
	}
	let mut decoder = Decoder::new(u32::from(bitness), bytes, DecoderOptions::NONE);
	let instruction = decoder.decode();
	if instruction.is_invalid()
	{
		return None;
	}

	let memory_width = u8::try_from(instruction.memory_size().size()).ok()?;
	let operand_count = instruction.op_count() as usize;
	let mut operands = [OperandKind::Other; 5];
	for (index, operand) in operands.iter_mut().take(operand_count).enumerate()
	{
		*operand = operand_kind(&instruction, index as u32, memory_width);
	}

	Some(DecodedInstruction {
		length: instruction.len() as u8,
		operation: operation(instruction.mnemonic()),
		operands,
		operand_count,
		memory_width,
	})
}

fn binary_group(operation: Operation) -> Option<u8>
{
	match operation
	{
		Operation::Add => Some(MmioBenchItem::ADD_R8_M8),
		Operation::Adc => Some(MmioBenchItem::ADC_R8_M8),
		Operation::Sub => Some(MmioBenchItem::SUB_R8_M8),
		Operation::Sbb => Some(MmioBenchItem::SBB_R8_M8),
		Operation::And => Some(MmioBenchItem::AND_R8_M8),
		Operation::Or => Some(MmioBenchItem::OR_R8_M8),
		Operation::Xor => Some(MmioBenchItem::XOR_R8_M8),
		Operation::Cmp => Some(MmioBenchItem::CMP_R8_M8),
		Operation::Test => Some(MmioBenchItem::TEST_R8_M8),
		_ => None,
	}
}

fn binary_form(operation: Operation, memory_width: u8, destination: OperandKind, source: OperandKind) -> Option<u8>
{
	let base = binary_group(operation)?;
	let offset = match (destination, source)
	{
		(OperandKind::Register { width, .. }, OperandKind::Memory) if width == memory_width => match width
		{
			1 => 0,
			2 => 1,
			4 => 2,
			8 => 3,
			_ => return None,
		},
		(OperandKind::Memory, OperandKind::Register { width, .. }) if width == memory_width => match width
		{
			1 => 4,
			2 => 5,
			4 => 6,
			8 => 7,
			_ => return None,
		},
		(OperandKind::Memory, OperandKind::Immediate { width }) => match (memory_width, width)
		{
			(1, 1) => 8,
			(2, 1) => 9,
			(2, 2) => 10,
			(4, 1) => 11,
			(4, 4) => 12,
			(8, 1) => 13,
			(8, 4) => 14,
			_ => return None,
		},
		_ => return None,
	};
	base.checked_add(offset)
}

fn mov_form(memory_width: u8, destination: OperandKind, source: OperandKind) -> Option<u8>
{
	match (destination, source, memory_width)
	{
		(OperandKind::Register { width: 1, .. }, OperandKind::Memory, 1) => Some(MmioBenchItem::MOV_R8_M8),
		(OperandKind::Register { width: 2, .. }, OperandKind::Memory, 2) => Some(MmioBenchItem::MOV_R16_M16),
		(OperandKind::Register { width: 4, .. }, OperandKind::Memory, 4) => Some(MmioBenchItem::MOV_R32_M32),
		(OperandKind::Register { width: 8, .. }, OperandKind::Memory, 8) => Some(MmioBenchItem::MOV_R64_M64),
		(OperandKind::Memory, OperandKind::Register { width: 1, .. }, 1) => Some(MmioBenchItem::MOV_M8_R8),
		(OperandKind::Memory, OperandKind::Register { width: 2, .. }, 2) => Some(MmioBenchItem::MOV_M16_R16),
		(OperandKind::Memory, OperandKind::Register { width: 4, .. }, 4) => Some(MmioBenchItem::MOV_M32_R32),
		(OperandKind::Memory, OperandKind::Register { width: 8, .. }, 8) => Some(MmioBenchItem::MOV_M64_R64),
		(OperandKind::Memory, OperandKind::Immediate { width: 1 }, 1) => Some(MmioBenchItem::MOV_M8_IMM8),
		(OperandKind::Memory, OperandKind::Immediate { width: 2 }, 2) => Some(MmioBenchItem::MOV_M16_IMM16),
		(OperandKind::Memory, OperandKind::Immediate { width: 4 }, 4) => Some(MmioBenchItem::MOV_M32_IMM32),
		(OperandKind::Memory, OperandKind::Immediate { width: 4 }, 8) => Some(MmioBenchItem::MOV_M64_IMM32),
		_ => None,
	}
}

fn extension_form(operation: Operation, memory_width: u8, destination: OperandKind, source: OperandKind) -> Option<u8>
{
	let (register_width, base) = match (destination, source, operation)
	{
		(OperandKind::Register { width, .. }, OperandKind::Memory, Operation::Movzx) => (width, MmioBenchItem::MOVZX_R16_M8),
		(OperandKind::Register { width, .. }, OperandKind::Memory, Operation::Movsx) => (width, MmioBenchItem::MOVSX_R16_M8),
		_ => return None,
	};
	let offset = match (operation, register_width, memory_width)
	{
		(Operation::Movzx, 2, 1) => 0,
		(Operation::Movzx, 4, 1) => 1,
		(Operation::Movzx, 4, 2) => 2,
		(Operation::Movzx, 8, 1) => 3,
		(Operation::Movzx, 8, 2) => 4,
		(Operation::Movsx, 2, 1) => 0,
		(Operation::Movsx, 4, 1) => 1,
		(Operation::Movsx, 4, 2) => 2,
		(Operation::Movsx, 8, 1) => 3,
		(Operation::Movsx, 8, 2) => 4,
		_ => return None,
	};
	base.checked_add(offset)
}

fn unary_form(operation: Operation, memory_width: u8) -> Option<u8>
{
	let base = match operation
	{
		Operation::Inc => MmioBenchItem::INC_M8,
		Operation::Dec => MmioBenchItem::DEC_M8,
		Operation::Neg => MmioBenchItem::NEG_M8,
		Operation::Not => MmioBenchItem::NOT_M8,
		_ => return None,
	};
	let offset = match memory_width
	{
		1 => 0,
		2 => 1,
		4 => 2,
		8 => 3,
		_ => return None,
	};
	base.checked_add(offset)
}

fn classify(instruction: &DecodedInstruction) -> Option<u8>
{
	if instruction.memory_width == 0 || instruction.operand_count == 0
	{
		return None;
	}
	let first = instruction.operands[0];
	let second = instruction.operands[1];
	match instruction.operation
	{
		Operation::Mov => mov_form(instruction.memory_width, first, second),
		Operation::Movzx | Operation::Movsx => extension_form(instruction.operation, instruction.memory_width, first, second),
		Operation::Movsxd =>
		{
			if matches!(first, OperandKind::Register { width: 8, .. })
				&& matches!(second, OperandKind::Memory)
				&& instruction.memory_width == 4
			{
				Some(MmioBenchItem::MOVSXD_R64_M32)
			}
			else
			{
				None
			}
		}
		Operation::Xchg =>
		{
			let (register_width, offset) = match (first, second)
			{
				(OperandKind::Register { width, .. }, OperandKind::Memory) => (width, 0),
				(OperandKind::Memory, OperandKind::Register { width, .. }) => (width, 4),
				_ => return None,
			};
			if register_width != instruction.memory_width
			{
				return None;
			}
			MmioBenchItem::XCHG_R8_M8.checked_add(
				offset
					+ match register_width
					{
						1 => 0,
						2 => 1,
						4 => 2,
						8 => 3,
						_ => return None,
					},
			)
		}
		Operation::Cmpxchg =>
		{
			if !matches!(first, OperandKind::Memory)
			{
				return None;
			}
			match (instruction.memory_width, second)
			{
				(1, OperandKind::Register { width: 1, .. }) => Some(MmioBenchItem::CMPXCHG_M8_R8),
				(2, OperandKind::Register { width: 2, .. }) => Some(MmioBenchItem::CMPXCHG_M16_R16),
				(4, OperandKind::Register { width: 4, .. }) => Some(MmioBenchItem::CMPXCHG_M32_R32),
				(8, OperandKind::Register { width: 8, .. }) => Some(MmioBenchItem::CMPXCHG_M64_R64),
				_ => None,
			}
		}
		Operation::Cmpxchg8b if matches!(first, OperandKind::Memory) && instruction.memory_width == 8 =>
		{
			Some(MmioBenchItem::CMPXCHG8B_M64)
		}
		Operation::Cmpxchg16b if matches!(first, OperandKind::Memory) && instruction.memory_width == 16 =>
		{
			Some(MmioBenchItem::CMPXCHG16B_M128)
		}
		Operation::Cmpxchg8b | Operation::Cmpxchg16b => None,
		Operation::Add
		| Operation::Adc
		| Operation::Sub
		| Operation::Sbb
		| Operation::And
		| Operation::Or
		| Operation::Xor
		| Operation::Cmp
		| Operation::Test => binary_form(instruction.operation, instruction.memory_width, first, second),
		Operation::Inc | Operation::Dec | Operation::Neg | Operation::Not =>
		{
			if matches!(first, OperandKind::Memory) { unary_form(instruction.operation, instruction.memory_width) } else { None }
		}
		Operation::Unsupported => None,
	}
}

fn output_register(instruction: &DecodedInstruction) -> (u8, u32)
{
	for operand in instruction.operands.iter().take(instruction.operand_count)
	{
		if let OperandKind::Register { width, index } = operand
		{
			return (*width, *index);
		}
	}
	(0, 0)
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let Some(instruction) = decode_instruction(item.bitness, bytes)
	else
	{
		return;
	};
	let Some(mnemonic) = classify(&instruction)
	else
	{
		return;
	};
	let (op_class, op_index) = output_register(&instruction);
	item.insn_len = instruction.length;
	item.mnemonic = mnemonic;
	item.op_class = op_class;
	item.op_index = op_index;
}
