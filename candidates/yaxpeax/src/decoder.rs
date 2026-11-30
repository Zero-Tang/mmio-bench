use common::MmioBenchItem;
use yaxpeax_arch::LengthedInstruction;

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

#[derive(Clone, Copy)]
struct OperandInfo
{
	kind: OperandKind,
}

impl OperandInfo
{
	const OTHER: Self = Self { kind: OperandKind::Other };
}

struct DecodedInstruction
{
	length: u8,
	operation: Operation,
	operands: [OperandInfo; 4],
	operand_count: u8,
	memory_width: u8,
}

macro_rules! decode_mode {
	($function:ident, $mode:ident $(, $wide_immediate:pat => $wide_immediate_kind:expr)?) => {
		fn $function(bytes: &[u8]) -> Option<DecodedInstruction>
		{
			use yaxpeax_x86::$mode::{InstDecoder, Opcode, Operand};

			let instruction = InstDecoder::default().decode_slice(bytes).ok()?;
			let operation = match instruction.opcode()
			{
				Opcode::MOV => Operation::Mov,
				Opcode::MOVZX => Operation::Movzx,
				Opcode::MOVSX => Operation::Movsx,
				Opcode::MOVSXD => Operation::Movsxd,
				Opcode::XCHG => Operation::Xchg,
				Opcode::CMPXCHG => Operation::Cmpxchg,
				Opcode::CMPXCHG8B => Operation::Cmpxchg8b,
				Opcode::CMPXCHG16B => Operation::Cmpxchg16b,
				Opcode::ADD => Operation::Add,
				Opcode::ADC => Operation::Adc,
				Opcode::SUB => Operation::Sub,
				Opcode::SBB => Operation::Sbb,
				Opcode::AND => Operation::And,
				Opcode::OR => Operation::Or,
				Opcode::XOR => Operation::Xor,
				Opcode::INC => Operation::Inc,
				Opcode::DEC => Operation::Dec,
				Opcode::NEG => Operation::Neg,
				Opcode::NOT => Operation::Not,
				Opcode::CMP => Operation::Cmp,
				Opcode::TEST => Operation::Test,
				_ => Operation::Unsupported,
			};
			let memory_width = instruction.mem_size().and_then(|size| size.bytes_size()).unwrap_or(0);
			let mut operands = [OperandInfo::OTHER; 4];
			let operand_count = instruction.operand_count();
			for index in 0..operand_count
			{
				if !instruction.operand_present(index)
				{
					continue;
				}
				let kind = match instruction.operand(index)
				{
					Operand::Register { reg } =>
					{
						let width = reg.width();
						if matches!(width, 1 | 2 | 4 | 8)
						{
							OperandKind::Register { width, index: reg.num() as u32 }
						}
						else
						{
							OperandKind::Other
						}
					}
					Operand::RegisterMaskMerge { reg, .. }
					| Operand::RegisterMaskMergeSae { reg, .. }
					| Operand::RegisterMaskMergeSaeNoround { reg, .. } =>
					{
						let width = reg.width();
						if matches!(width, 1 | 2 | 4 | 8)
						{
							OperandKind::Register { width, index: reg.num() as u32 }
						}
						else
						{
							OperandKind::Other
						}
					}
					Operand::ImmediateI8 { .. } | Operand::ImmediateU8 { .. } => OperandKind::Immediate { width: 1 },
					Operand::ImmediateI16 { .. } | Operand::ImmediateU16 { .. } => OperandKind::Immediate { width: 2 },
					Operand::ImmediateI32 { .. } | Operand::ImmediateU32 { .. } => OperandKind::Immediate { width: 4 },
					$($wide_immediate => $wide_immediate_kind,)?
					_ if memory_width != 0 => OperandKind::Memory,
					_ => OperandKind::Other,
				};
				operands[index as usize] = OperandInfo { kind };
			}
			Some(DecodedInstruction { length: instruction.len().to_const() as u8, operation, operands, operand_count, memory_width })
		}
	};
}

decode_mode!(decode_16, real_mode);
decode_mode!(decode_32, protected_mode);
// Long-mode imm32 operands on 64-bit memory instructions are exposed as 64-bit immediates.
decode_mode!(
	decode_64,
	long_mode,
	Operand::ImmediateI64 { .. } | Operand::ImmediateU64 { .. } => OperandKind::Immediate { width: 4 }
);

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
	let first = instruction.operands[0].kind;
	let second = instruction.operands[1].kind;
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
			let (register, offset) = match (first, second)
			{
				(OperandKind::Register { width, .. }, OperandKind::Memory) => (width, 0),
				(OperandKind::Memory, OperandKind::Register { width, .. }) => (width, 4),
				_ => return None,
			};
			if register != instruction.memory_width
			{
				return None;
			}
			MmioBenchItem::XCHG_R8_M8.checked_add(
				offset
					+ match register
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
			if matches!(first, OperandKind::Memory)
			{
				match (instruction.memory_width, second)
				{
					(1, OperandKind::Register { width: 1, .. }) => Some(MmioBenchItem::CMPXCHG_M8_R8),
					(2, OperandKind::Register { width: 2, .. }) => Some(MmioBenchItem::CMPXCHG_M16_R16),
					(4, OperandKind::Register { width: 4, .. }) => Some(MmioBenchItem::CMPXCHG_M32_R32),
					(8, OperandKind::Register { width: 8, .. }) => Some(MmioBenchItem::CMPXCHG_M64_R64),
					_ => None,
				}
			}
			else
			{
				None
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
	for operand in instruction.operands.iter().take(instruction.operand_count as usize)
	{
		if let OperandKind::Register { width, index } = operand.kind
		{
			return (width, index);
		}
	}
	(0, 0)
}

pub fn decode(item: &mut MmioBenchItem, bytes: &[u8])
{
	let Some(instruction) = (match item.bitness
	{
		16 => decode_16(bytes),
		32 => decode_32(bytes),
		64 => decode_64(bytes),
		_ => None,
	})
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
