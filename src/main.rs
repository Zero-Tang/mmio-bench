#![no_std]
#![no_main]

extern crate alloc;

mod timer;

use alloc::{string::String, vec::Vec};
use common::{
	BS_TABLE, IMAGE_INFO, MMIO_BENCHMARK_PROTOCOL_GUID, MmioBenchItem, MmioBenchmarkProtocol, efi_init, handle_protocol, println,
	shutdown,
};
use core::{
	arch::x86_64::{__cpuid, _rdrand64_step},
	fmt::Write,
	mem::MaybeUninit,
	ptr::null_mut,
	slice,
	sync::atomic::Ordering,
};
use iced_x86::{Code, Encoder, Instruction, MemoryOperand, Register};
use r_efi::{
	efi::{BY_PROTOCOL, Boolean, Handle, Status, SystemTable},
	protocols::{
		device_path::{self, End, Media, TYPE_END, TYPE_MEDIA},
		file, simple_file_system,
	},
};
use timer::BenchmarkTimer;

const INSTRUCTION_BUFFER_SIZE: usize = 1 << 26;
const GENERATED_FORM_COUNT: usize = 177;
const RESULT_FILE_NAME: &str = "result.json";

fn rdrand_u64() -> Option<u64>
{
	for _ in 0..10
	{
		let mut value = 0;
		if unsafe { _rdrand64_step(&mut value) } != 0
		{
			return Some(value);
		}
	}
	None
}

fn generate_instruction(random: u64) -> Result<Instruction, iced_x86::IcedError>
{
	const LOAD_CODES: [Code; 4] = [Code::Mov_r8_rm8, Code::Mov_r16_rm16, Code::Mov_r32_rm32, Code::Mov_r64_rm64];
	const STORE_CODES: [Code; 4] = [Code::Mov_rm8_r8, Code::Mov_rm16_r16, Code::Mov_rm32_r32, Code::Mov_rm64_r64];
	const XCHG_STORE_CODES: [Code; 4] = [Code::Xchg_rm8_r8, Code::Xchg_rm16_r16, Code::Xchg_rm32_r32, Code::Xchg_rm64_r64];
	const CMPXCHG_CODES: [Code; 4] = [Code::Cmpxchg_rm8_r8, Code::Cmpxchg_rm16_r16, Code::Cmpxchg_rm32_r32, Code::Cmpxchg_rm64_r64];
	const REG_MEM_CODES: [[Code; 4]; 8] = [
		[Code::Add_r8_rm8, Code::Add_r16_rm16, Code::Add_r32_rm32, Code::Add_r64_rm64],
		[Code::Adc_r8_rm8, Code::Adc_r16_rm16, Code::Adc_r32_rm32, Code::Adc_r64_rm64],
		[Code::Sub_r8_rm8, Code::Sub_r16_rm16, Code::Sub_r32_rm32, Code::Sub_r64_rm64],
		[Code::Sbb_r8_rm8, Code::Sbb_r16_rm16, Code::Sbb_r32_rm32, Code::Sbb_r64_rm64],
		[Code::And_r8_rm8, Code::And_r16_rm16, Code::And_r32_rm32, Code::And_r64_rm64],
		[Code::Or_r8_rm8, Code::Or_r16_rm16, Code::Or_r32_rm32, Code::Or_r64_rm64],
		[Code::Xor_r8_rm8, Code::Xor_r16_rm16, Code::Xor_r32_rm32, Code::Xor_r64_rm64],
		[Code::Cmp_r8_rm8, Code::Cmp_r16_rm16, Code::Cmp_r32_rm32, Code::Cmp_r64_rm64],
	];
	const MEM_REG_CODES: [[Code; 4]; 8] = [
		[Code::Add_rm8_r8, Code::Add_rm16_r16, Code::Add_rm32_r32, Code::Add_rm64_r64],
		[Code::Adc_rm8_r8, Code::Adc_rm16_r16, Code::Adc_rm32_r32, Code::Adc_rm64_r64],
		[Code::Sub_rm8_r8, Code::Sub_rm16_r16, Code::Sub_rm32_r32, Code::Sub_rm64_r64],
		[Code::Sbb_rm8_r8, Code::Sbb_rm16_r16, Code::Sbb_rm32_r32, Code::Sbb_rm64_r64],
		[Code::And_rm8_r8, Code::And_rm16_r16, Code::And_rm32_r32, Code::And_rm64_r64],
		[Code::Or_rm8_r8, Code::Or_rm16_r16, Code::Or_rm32_r32, Code::Or_rm64_r64],
		[Code::Xor_rm8_r8, Code::Xor_rm16_r16, Code::Xor_rm32_r32, Code::Xor_rm64_r64],
		[Code::Cmp_rm8_r8, Code::Cmp_rm16_r16, Code::Cmp_rm32_r32, Code::Cmp_rm64_r64],
	];
	const TEST_CODES: [Code; 4] = [Code::Test_rm8_r8, Code::Test_rm16_r16, Code::Test_rm32_r32, Code::Test_rm64_r64];
	const UNARY_CODES: [[Code; 4]; 4] = [
		[Code::Inc_rm8, Code::Inc_rm16, Code::Inc_rm32, Code::Inc_rm64],
		[Code::Dec_rm8, Code::Dec_rm16, Code::Dec_rm32, Code::Dec_rm64],
		[Code::Neg_rm8, Code::Neg_rm16, Code::Neg_rm32, Code::Neg_rm64],
		[Code::Not_rm8, Code::Not_rm16, Code::Not_rm32, Code::Not_rm64],
	];
	const MOV_IMMEDIATE_CODES: [Code; 4] = [Code::Mov_rm8_imm8, Code::Mov_rm16_imm16, Code::Mov_rm32_imm32, Code::Mov_rm64_imm32];
	const EXTENSION_CODES: [(Code, usize); 11] = [
		(Code::Movzx_r16_rm8, 1),
		(Code::Movzx_r32_rm8, 2),
		(Code::Movzx_r32_rm16, 2),
		(Code::Movzx_r64_rm8, 3),
		(Code::Movzx_r64_rm16, 3),
		(Code::Movsx_r16_rm8, 1),
		(Code::Movsx_r32_rm8, 2),
		(Code::Movsx_r32_rm16, 2),
		(Code::Movsx_r64_rm8, 3),
		(Code::Movsx_r64_rm16, 3),
		(Code::Movsxd_r64_rm32, 3),
	];
	const IMMEDIATE_CODES: [[Code; 7]; 8] = [
		[
			Code::Add_rm8_imm8,
			Code::Add_rm16_imm8,
			Code::Add_rm16_imm16,
			Code::Add_rm32_imm8,
			Code::Add_rm32_imm32,
			Code::Add_rm64_imm8,
			Code::Add_rm64_imm32,
		],
		[
			Code::Adc_rm8_imm8,
			Code::Adc_rm16_imm8,
			Code::Adc_rm16_imm16,
			Code::Adc_rm32_imm8,
			Code::Adc_rm32_imm32,
			Code::Adc_rm64_imm8,
			Code::Adc_rm64_imm32,
		],
		[
			Code::Sub_rm8_imm8,
			Code::Sub_rm16_imm8,
			Code::Sub_rm16_imm16,
			Code::Sub_rm32_imm8,
			Code::Sub_rm32_imm32,
			Code::Sub_rm64_imm8,
			Code::Sub_rm64_imm32,
		],
		[
			Code::Sbb_rm8_imm8,
			Code::Sbb_rm16_imm8,
			Code::Sbb_rm16_imm16,
			Code::Sbb_rm32_imm8,
			Code::Sbb_rm32_imm32,
			Code::Sbb_rm64_imm8,
			Code::Sbb_rm64_imm32,
		],
		[
			Code::And_rm8_imm8,
			Code::And_rm16_imm8,
			Code::And_rm16_imm16,
			Code::And_rm32_imm8,
			Code::And_rm32_imm32,
			Code::And_rm64_imm8,
			Code::And_rm64_imm32,
		],
		[
			Code::Or_rm8_imm8,
			Code::Or_rm16_imm8,
			Code::Or_rm16_imm16,
			Code::Or_rm32_imm8,
			Code::Or_rm32_imm32,
			Code::Or_rm64_imm8,
			Code::Or_rm64_imm32,
		],
		[
			Code::Xor_rm8_imm8,
			Code::Xor_rm16_imm8,
			Code::Xor_rm16_imm16,
			Code::Xor_rm32_imm8,
			Code::Xor_rm32_imm32,
			Code::Xor_rm64_imm8,
			Code::Xor_rm64_imm32,
		],
		[
			Code::Cmp_rm8_imm8,
			Code::Cmp_rm16_imm8,
			Code::Cmp_rm16_imm16,
			Code::Cmp_rm32_imm8,
			Code::Cmp_rm32_imm32,
			Code::Cmp_rm64_imm8,
			Code::Cmp_rm64_imm32,
		],
	];
	const TEST_IMMEDIATE_CODES: [Code; 4] = [Code::Test_rm8_imm8, Code::Test_rm16_imm16, Code::Test_rm32_imm32, Code::Test_rm64_imm32];
	const REGISTERS: [[Register; 4]; 4] = [
		[Register::AL, Register::CL, Register::DL, Register::BL],
		[Register::AX, Register::CX, Register::DX, Register::BX],
		[Register::EAX, Register::ECX, Register::EDX, Register::EBX],
		[Register::RAX, Register::RCX, Register::RDX, Register::RBX],
	];
	const MEMORY_BASES: [Register; 16] = [
		Register::RAX,
		Register::RCX,
		Register::RDX,
		Register::RBX,
		Register::RSP,
		Register::RBP,
		Register::RSI,
		Register::RDI,
		Register::R8,
		Register::R9,
		Register::R10,
		Register::R11,
		Register::R12,
		Register::R13,
		Register::R14,
		Register::R15,
	];

	let form = random as usize % GENERATED_FORM_COUNT;
	let width = form % 4;
	let register = REGISTERS[width][(random >> 8) as usize & 3];
	let memory = MemoryOperand::with_base_displ(MEMORY_BASES[(random >> 16) as usize & 15], ((random >> 24) as i8) as i64);
	let immediate = ((random >> 32) as i8) as i32;

	match form
	{
		0..4 => Instruction::with2(LOAD_CODES[width], register, memory),
		4..8 => Instruction::with2(STORE_CODES[width], memory, register),
		8..12 => Instruction::with2(XCHG_STORE_CODES[width], memory, register),
		12..16 => Instruction::with2(CMPXCHG_CODES[width], memory, register),
		16..80 =>
		{
			let operation = (form - 16) / 8;
			let direction = (form - 16) % 8 / 4;
			let width = (form - 16) % 4;
			if direction == 0
			{
				Instruction::with2(REG_MEM_CODES[operation][width], register, memory)
			}
			else
			{
				Instruction::with2(MEM_REG_CODES[operation][width], memory, register)
			}
		}
		80..84 => Instruction::with2(TEST_CODES[width], memory, register),
		84..100 =>
		{
			let operation = (form - 84) / 4;
			let width = (form - 84) % 4;
			Instruction::with1(UNARY_CODES[operation][width], memory)
		}
		100..104 => Instruction::with2(MOV_IMMEDIATE_CODES[form - 100], memory, immediate),
		104..115 =>
		{
			let (code, register_width) = EXTENSION_CODES[form - 104];
			let register = REGISTERS[register_width][(random >> 8) as usize & 3];
			Instruction::with2(code, register, memory)
		}
		115 => Instruction::with1(Code::Cmpxchg8b_m64, memory),
		116 => Instruction::with1(Code::Cmpxchg16b_m128, memory),
		117..173 =>
		{
			let operation = (form - 117) / 7;
			let immediate_form = (form - 117) % 7;
			Instruction::with2(IMMEDIATE_CODES[operation][immediate_form], memory, immediate)
		}
		173..177 => Instruction::with2(TEST_IMMEDIATE_CODES[form - 173], memory, immediate),
		_ => unreachable!(),
	}
}

fn load_driver(source_image: Handle, file_path: &str) -> Option<Handle>
{
	// Locate the loaded image protocol.
	let loaded_image = unsafe { &*IMAGE_INFO.load(Ordering::Relaxed) };
	// Get Device Path Root
	let root_path: *mut device_path::Protocol =
		unsafe { handle_protocol(loaded_image.device_handle, device_path::PROTOCOL_GUID) }.unwrap();
	// Build Path.
	let mut full_path_raw: Vec<u8> = Vec::new();
	// Copy Root Device Path.
	let mut cur_node = unsafe { &*root_path };
	while cur_node.r#type != TYPE_END
	{
		let len = u16::from_ne_bytes(cur_node.length) as usize;
		let p = &raw const *cur_node;
		full_path_raw.extend_from_slice(unsafe { slice::from_raw_parts(p.cast(), len) });
		cur_node = unsafe { &*p.byte_add(len) };
	}
	// Append File Path into Root Device Path.
	let mut file_name_len: usize = 4;
	full_path_raw.push(TYPE_MEDIA);
	full_path_raw.push(Media::SUBTYPE_FILE_PATH);
	full_path_raw.extend_from_slice(&0u16.to_ne_bytes());
	for c in file_path.encode_utf16()
	{
		full_path_raw.extend_from_slice(&c.to_ne_bytes());
		file_name_len += 2;
	}
	// Must be null-terminated.
	full_path_raw.extend_from_slice(&0u16.to_ne_bytes());
	file_name_len += 2;
	// Set the size.
	unsafe {
		let fn_len: *mut u16 = full_path_raw.as_mut_ptr().byte_add(full_path_raw.len() - file_name_len).cast();
		*fn_len.add(1) = file_name_len as u16;
	}
	// Terminate the file path.
	full_path_raw.push(TYPE_END);
	full_path_raw.push(End::SUBTYPE_ENTIRE);
	full_path_raw.extend_from_slice(&4u16.to_ne_bytes());
	unsafe {
		let mut handle: MaybeUninit<Handle> = MaybeUninit::uninit();
		let bs = &*BS_TABLE.load(Ordering::Relaxed);
		let st = (bs.load_image)(Boolean::FALSE, source_image, full_path_raw.as_mut_ptr().cast(), null_mut(), 0, handle.as_mut_ptr());
		if st.is_error()
		{
			println!("Failed to load image! Reason: {st}");
			None
		}
		else
		{
			Some(handle.assume_init())
		}
	}
}

fn benchmark(protocol: &MmioBenchmarkProtocol, ins_buff: &[u8], instruction_lengths: &[u8]) -> usize
{
	let mut offset = 0;
	let mut decoded_count = 0;
	for &length in instruction_lengths
	{
		let length = length as usize;
		let mut item = MmioBenchItem { rip: offset as u64, bitness: 64, insn_len: 0, mnemonic: 0, op_class: 0, op_index: 0 };
		unsafe {
			(protocol.decode_fn)(&mut item, ins_buff[offset..offset + length].as_ptr(), length);
		}
		if item.insn_len != 0
		{
			decoded_count += 1;
		}
		offset += length;
	}
	decoded_count
}

fn write_result_file(file_name: &str, content: &[u8]) -> Result<(), Status>
{
	// Obtain the simple file system protocol of the device hosting this image.
	let fs: *mut simple_file_system::Protocol = unsafe {
		let image = &*IMAGE_INFO.load(Ordering::Relaxed);
		handle_protocol(image.device_handle, simple_file_system::PROTOCOL_GUID)?
	};
	let mut name: Vec<u16> = file_name.encode_utf16().chain(core::iter::once(0)).collect();
	unsafe {
		let mut volume: MaybeUninit<*mut file::Protocol> = MaybeUninit::uninit();
		let status = ((*fs).open_volume)(fs, volume.as_mut_ptr());
		if status.is_error()
		{
			return Err(status);
		}
		let volume = volume.assume_init();
		// `open` never truncates, so delete the stale file first. A successful `delete` also closes the file.
		let mut stale: *mut file::Protocol = null_mut();
		if !((*volume).open)(volume, &mut stale, name.as_mut_ptr(), file::MODE_READ | file::MODE_WRITE, 0).is_error()
		{
			((*stale).delete)(stale);
		}
		let mut file_handle: MaybeUninit<*mut file::Protocol> = MaybeUninit::uninit();
		let mut status = ((*volume).open)(
			volume,
			file_handle.as_mut_ptr(),
			name.as_mut_ptr(),
			file::MODE_READ | file::MODE_WRITE | file::MODE_CREATE,
			file::ARCHIVE,
		);
		if status.is_error()
		{
			((*volume).close)(volume);
			return Err(status);
		}
		let file_handle = file_handle.assume_init();
		let mut length = content.len();
		status = ((*file_handle).write)(file_handle, &mut length, content.as_ptr().cast_mut().cast());
		let close_status = ((*file_handle).close)(file_handle);
		((*volume).close)(volume);
		if status.is_error()
		{
			return Err(status);
		}
		if close_status.is_error()
		{
			return Err(close_status);
		}
	}
	Ok(())
}

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image_handle: Handle, system_table: *mut SystemTable) -> Status
{
	unsafe {
		efi_init(image_handle, system_table);
	}
	println!("Welcome to MMIO Benchmarker!");
	// Detect rdrand availability
	if __cpuid(1).ecx & (1 << 30) == 0
	{
		println!("This CPU does not support RDRAND.");
		shutdown();
	}
	// Generate MMIO instructions.
	let ins_buff: Vec<u8> = Vec::with_capacity(INSTRUCTION_BUFFER_SIZE);
	let mut encoder = Encoder::new(64);
	encoder.set_buffer(ins_buff);
	let mut instruction_lengths = Vec::new();
	let mut encoded_len = 0;
	while encoded_len + 15 <= INSTRUCTION_BUFFER_SIZE
	{
		let Some(random) = rdrand_u64()
		else
		{
			println!("RDRAND failed after 10 attempts.");
			shutdown();
		};
		let instruction = match generate_instruction(random)
		{
			Ok(instruction) => instruction,
			Err(error) =>
			{
				println!("Failed to construct instruction: {:?}", error);
				shutdown();
			}
		};
		match encoder.encode(&instruction, encoded_len as u64)
		{
			Ok(length) =>
			{
				encoded_len += length;
				instruction_lengths.push(length as u8);
			}
			Err(error) =>
			{
				println!("Failed to encode instruction: {:?}", error);
				shutdown();
			}
		}
	}
	let ins_buff = encoder.take_buffer();
	println!("Generated {} bytes of MMIO instructions.", ins_buff.len());
	// Load and start decoder drivers.
	let start_image = unsafe { (*BS_TABLE.load(Ordering::Relaxed)).start_image };
	const DRIVER_PATHS: &[&str] = &[
		"\\yaxpeax.efi",
		"\\iced-x86.efi",
		"\\fadec.efi",
		"\\zydis.efi",
		"\\distorm.efi",
		"\\bddisasm.efi",
		"\\capstone.efi",
		"\\xed.efi",
	];
	for driver_path in DRIVER_PATHS.iter().copied()
	{
		let Some(driver_handle) = load_driver(image_handle, driver_path)
		else
		{
			shutdown();
		};
		let start_status = unsafe { start_image(driver_handle, null_mut(), null_mut()) };
		if start_status.is_error()
		{
			println!("Failed to start decoder driver {}: {start_status}", driver_path);
			shutdown();
		}
	}
	// Find every installed benchmark protocol.
	let mut protocol_guid = MMIO_BENCHMARK_PROTOCOL_GUID;
	let mut protocol_handle_count = 0;
	let mut protocol_handles: *mut Handle = null_mut();
	let boot_services = unsafe { &*BS_TABLE.load(Ordering::Relaxed) };
	let locate_status = unsafe {
		(boot_services.locate_handle_buffer)(
			BY_PROTOCOL,
			&mut protocol_guid,
			null_mut(),
			&mut protocol_handle_count,
			&mut protocol_handles,
		)
	};
	if locate_status.is_error()
	{
		println!("Failed to locate benchmark protocols: {locate_status}");
		shutdown();
	}
	if protocol_handle_count == 0 || protocol_handles.is_null()
	{
		println!("Protocol search returned no benchmark handles.");
		shutdown();
	}
	let mut benchmark_protocols: Vec<*mut MmioBenchmarkProtocol> = Vec::with_capacity(protocol_handle_count);
	for (index, handle) in unsafe { slice::from_raw_parts(protocol_handles, protocol_handle_count) }.iter().copied().enumerate()
	{
		match unsafe { handle_protocol(handle, MMIO_BENCHMARK_PROTOCOL_GUID) }
		{
			Ok(protocol) => benchmark_protocols.push(protocol),
			Err(error) =>
			{
				let free_status = unsafe { (boot_services.free_pool)(protocol_handles.cast()) };
				if free_status.is_error()
				{
					println!("Failed to free benchmark handle buffer: {free_status}");
				}
				println!("Failed to get benchmark protocol for handle {}: {error}", index);
				shutdown();
			}
		}
	}
	let free_status = unsafe { (boot_services.free_pool)(protocol_handles.cast()) };
	if free_status.is_error()
	{
		println!("Failed to free benchmark handle buffer: {free_status}");
		shutdown();
	}
	let instruction_count = instruction_lengths.len();
	let timer = match unsafe { BenchmarkTimer::new(&*system_table) }
	{
		Ok(timer) => timer,
		Err(error) =>
		{
			println!("Failed to initialize HPET timer: {:?}", error);
			shutdown();
		}
	};
	let mut results: Vec<(String, usize, u128)> = Vec::new();
	for protocol in benchmark_protocols
	{
		let protocol = unsafe { &*protocol };
		let name = match unsafe { protocol.name() }
		{
			Ok(name) => name,
			Err(error) =>
			{
				println!("Benchmark protocol has an invalid UTF-8 name: {error}");
				shutdown();
			}
		};
		let start = timer.now();
		let decoded_count = benchmark(protocol, &ins_buff, &instruction_lengths);
		let Some(elapsed_nanoseconds) = timer.elapsed_nanoseconds(start, timer.now())
		else
		{
			println!("HPET counter returned an out-of-range value.");
			shutdown();
		};
		println!(
			"{} decoded {} of {} generated MMIO instructions in {}.{:03} ms.",
			name,
			decoded_count,
			instruction_count,
			elapsed_nanoseconds / 1_000_000,
			elapsed_nanoseconds / 1_000 % 1_000
		);
		results.push((String::from(name), decoded_count, elapsed_nanoseconds));
	}
	// Format the results into a JSON file and store it in the root directory of the UEFI image.
	let mut json = String::new();
	let _ = write!(json, "{{\"instruction_count\":{instruction_count},\"results\":{{");
	for (index, (name, decoded_count, elapsed_nanoseconds)) in results.iter().enumerate()
	{
		let _ = write!(
			json,
			"{}\"{name}\":{{\"decoded\":{decoded_count},\"elapsed_nanoseconds\":{elapsed_nanoseconds}}}",
			if index == 0 { "" } else { "," }
		);
	}
	let _ = write!(json, "}}}}");
	match write_result_file(RESULT_FILE_NAME, json.as_bytes())
	{
		Ok(()) => println!("Benchmark results are stored in the root directory of the UEFI image as {RESULT_FILE_NAME}."),
		Err(error) => println!("Failed to store benchmark results in the UEFI image: {error}"),
	}
	shutdown();
}
