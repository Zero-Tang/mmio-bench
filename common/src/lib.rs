#![no_std]

use core::{
	alloc::{Allocator, GlobalAlloc, Layout},
	ffi::c_void,
	fmt,
	mem::MaybeUninit,
	ptr::null_mut,
	sync::atomic::{AtomicPtr, Ordering},
};

use alloc::{alloc::Global, vec::Vec};
use r_efi::{
	efi::{BOOT_SERVICES_DATA, BootServices, Guid, Handle, NATIVE_INTERFACE, RESET_SHUTDOWN, RuntimeServices, Status, SystemTable},
	protocols::{loaded_image, simple_text_output},
};

extern crate alloc;

pub static IMAGE_INFO: AtomicPtr<loaded_image::Protocol> = AtomicPtr::new(null_mut());
pub static STDOUT_PROTOCOL: AtomicPtr<simple_text_output::Protocol> = AtomicPtr::new(null_mut());
pub static BS_TABLE: AtomicPtr<BootServices> = AtomicPtr::new(null_mut());
pub static RT_TABLE: AtomicPtr<RuntimeServices> = AtomicPtr::new(null_mut());
#[global_allocator]
static UEFI_ALLOCATOR: UefiAllocator = UefiAllocator;

pub const MMIO_BENCHMARK_PROTOCOL_GUID: Guid = Guid::from_bytes(b"\x0b\xb7@\x80\x06\x02D\xef\xb3o\x0b\x1apw\xf4\"");

#[repr(C)]
pub struct MmioBenchItem
{
	// The following fields are set before benchmarking.
	pub rip: u64,
	pub bitness: u8,
	// The following fields are set by the decoder.
	pub insn_len: u8, // Set to 0 if instruction is not known as MMIO.
	pub mnemonic: u8,
	pub op_class: u8,  // General-purpose register width in bytes; 0 if there is no explicit GPR operand.
	pub op_index: u32, // yaxpeax register number for the explicit GPR operand; 0 if absent.
}

impl MmioBenchItem
{
	pub const MOV_R8_M8: u8 = 0;
	pub const MOV_R16_M16: u8 = 1;
	pub const MOV_R32_M32: u8 = 2;
	pub const MOV_R64_M64: u8 = 3;
	pub const MOV_M8_R8: u8 = 4;
	pub const MOV_M16_R16: u8 = 5;
	pub const MOV_M32_R32: u8 = 6;
	pub const MOV_M64_R64: u8 = 7;
	pub const MOV_M8_IMM8: u8 = 8;
	pub const MOV_M16_IMM16: u8 = 9;
	pub const MOV_M32_IMM32: u8 = 10;
	pub const MOV_M64_IMM32: u8 = 11;

	pub const MOVZX_R16_M8: u8 = 12;
	pub const MOVZX_R32_M8: u8 = 13;
	pub const MOVZX_R32_M16: u8 = 14;
	pub const MOVZX_R64_M8: u8 = 15;
	pub const MOVZX_R64_M16: u8 = 16;
	pub const MOVSX_R16_M8: u8 = 17;
	pub const MOVSX_R32_M8: u8 = 18;
	pub const MOVSX_R32_M16: u8 = 19;
	pub const MOVSX_R64_M8: u8 = 20;
	pub const MOVSX_R64_M16: u8 = 21;
	pub const MOVSXD_R64_M32: u8 = 22;

	pub const XCHG_R8_M8: u8 = 23;
	pub const XCHG_R16_M16: u8 = 24;
	pub const XCHG_R32_M32: u8 = 25;
	pub const XCHG_R64_M64: u8 = 26;
	pub const XCHG_M8_R8: u8 = 27;
	pub const XCHG_M16_R16: u8 = 28;
	pub const XCHG_M32_R32: u8 = 29;
	pub const XCHG_M64_R64: u8 = 30;

	pub const CMPXCHG_M8_R8: u8 = 31;
	pub const CMPXCHG_M16_R16: u8 = 32;
	pub const CMPXCHG_M32_R32: u8 = 33;
	pub const CMPXCHG_M64_R64: u8 = 34;
	pub const CMPXCHG8B_M64: u8 = 35;
	pub const CMPXCHG16B_M128: u8 = 36;

	pub const ADD_R8_M8: u8 = 37;
	pub const ADD_R16_M16: u8 = 38;
	pub const ADD_R32_M32: u8 = 39;
	pub const ADD_R64_M64: u8 = 40;
	pub const ADD_M8_R8: u8 = 41;
	pub const ADD_M16_R16: u8 = 42;
	pub const ADD_M32_R32: u8 = 43;
	pub const ADD_M64_R64: u8 = 44;
	pub const ADD_M8_IMM8: u8 = 45;
	pub const ADD_M16_IMM8: u8 = 46;
	pub const ADD_M16_IMM16: u8 = 47;
	pub const ADD_M32_IMM8: u8 = 48;
	pub const ADD_M32_IMM32: u8 = 49;
	pub const ADD_M64_IMM8: u8 = 50;
	pub const ADD_M64_IMM32: u8 = 51;

	pub const ADC_R8_M8: u8 = 52;
	pub const ADC_R16_M16: u8 = 53;
	pub const ADC_R32_M32: u8 = 54;
	pub const ADC_R64_M64: u8 = 55;
	pub const ADC_M8_R8: u8 = 56;
	pub const ADC_M16_R16: u8 = 57;
	pub const ADC_M32_R32: u8 = 58;
	pub const ADC_M64_R64: u8 = 59;
	pub const ADC_M8_IMM8: u8 = 60;
	pub const ADC_M16_IMM8: u8 = 61;
	pub const ADC_M16_IMM16: u8 = 62;
	pub const ADC_M32_IMM8: u8 = 63;
	pub const ADC_M32_IMM32: u8 = 64;
	pub const ADC_M64_IMM8: u8 = 65;
	pub const ADC_M64_IMM32: u8 = 66;

	pub const SUB_R8_M8: u8 = 67;
	pub const SUB_R16_M16: u8 = 68;
	pub const SUB_R32_M32: u8 = 69;
	pub const SUB_R64_M64: u8 = 70;
	pub const SUB_M8_R8: u8 = 71;
	pub const SUB_M16_R16: u8 = 72;
	pub const SUB_M32_R32: u8 = 73;
	pub const SUB_M64_R64: u8 = 74;
	pub const SUB_M8_IMM8: u8 = 75;
	pub const SUB_M16_IMM8: u8 = 76;
	pub const SUB_M16_IMM16: u8 = 77;
	pub const SUB_M32_IMM8: u8 = 78;
	pub const SUB_M32_IMM32: u8 = 79;
	pub const SUB_M64_IMM8: u8 = 80;
	pub const SUB_M64_IMM32: u8 = 81;

	pub const SBB_R8_M8: u8 = 82;
	pub const SBB_R16_M16: u8 = 83;
	pub const SBB_R32_M32: u8 = 84;
	pub const SBB_R64_M64: u8 = 85;
	pub const SBB_M8_R8: u8 = 86;
	pub const SBB_M16_R16: u8 = 87;
	pub const SBB_M32_R32: u8 = 88;
	pub const SBB_M64_R64: u8 = 89;
	pub const SBB_M8_IMM8: u8 = 90;
	pub const SBB_M16_IMM8: u8 = 91;
	pub const SBB_M16_IMM16: u8 = 92;
	pub const SBB_M32_IMM8: u8 = 93;
	pub const SBB_M32_IMM32: u8 = 94;
	pub const SBB_M64_IMM8: u8 = 95;
	pub const SBB_M64_IMM32: u8 = 96;

	pub const AND_R8_M8: u8 = 97;
	pub const AND_R16_M16: u8 = 98;
	pub const AND_R32_M32: u8 = 99;
	pub const AND_R64_M64: u8 = 100;
	pub const AND_M8_R8: u8 = 101;
	pub const AND_M16_R16: u8 = 102;
	pub const AND_M32_R32: u8 = 103;
	pub const AND_M64_R64: u8 = 104;
	pub const AND_M8_IMM8: u8 = 105;
	pub const AND_M16_IMM8: u8 = 106;
	pub const AND_M16_IMM16: u8 = 107;
	pub const AND_M32_IMM8: u8 = 108;
	pub const AND_M32_IMM32: u8 = 109;
	pub const AND_M64_IMM8: u8 = 110;
	pub const AND_M64_IMM32: u8 = 111;

	pub const OR_R8_M8: u8 = 112;
	pub const OR_R16_M16: u8 = 113;
	pub const OR_R32_M32: u8 = 114;
	pub const OR_R64_M64: u8 = 115;
	pub const OR_M8_R8: u8 = 116;
	pub const OR_M16_R16: u8 = 117;
	pub const OR_M32_R32: u8 = 118;
	pub const OR_M64_R64: u8 = 119;
	pub const OR_M8_IMM8: u8 = 120;
	pub const OR_M16_IMM8: u8 = 121;
	pub const OR_M16_IMM16: u8 = 122;
	pub const OR_M32_IMM8: u8 = 123;
	pub const OR_M32_IMM32: u8 = 124;
	pub const OR_M64_IMM8: u8 = 125;
	pub const OR_M64_IMM32: u8 = 126;

	pub const XOR_R8_M8: u8 = 127;
	pub const XOR_R16_M16: u8 = 128;
	pub const XOR_R32_M32: u8 = 129;
	pub const XOR_R64_M64: u8 = 130;
	pub const XOR_M8_R8: u8 = 131;
	pub const XOR_M16_R16: u8 = 132;
	pub const XOR_M32_R32: u8 = 133;
	pub const XOR_M64_R64: u8 = 134;
	pub const XOR_M8_IMM8: u8 = 135;
	pub const XOR_M16_IMM8: u8 = 136;
	pub const XOR_M16_IMM16: u8 = 137;
	pub const XOR_M32_IMM8: u8 = 138;
	pub const XOR_M32_IMM32: u8 = 139;
	pub const XOR_M64_IMM8: u8 = 140;
	pub const XOR_M64_IMM32: u8 = 141;

	pub const INC_M8: u8 = 142;
	pub const INC_M16: u8 = 143;
	pub const INC_M32: u8 = 144;
	pub const INC_M64: u8 = 145;
	pub const DEC_M8: u8 = 146;
	pub const DEC_M16: u8 = 147;
	pub const DEC_M32: u8 = 148;
	pub const DEC_M64: u8 = 149;
	pub const NEG_M8: u8 = 150;
	pub const NEG_M16: u8 = 151;
	pub const NEG_M32: u8 = 152;
	pub const NEG_M64: u8 = 153;
	pub const NOT_M8: u8 = 154;
	pub const NOT_M16: u8 = 155;
	pub const NOT_M32: u8 = 156;
	pub const NOT_M64: u8 = 157;

	pub const CMP_R8_M8: u8 = 158;
	pub const CMP_R16_M16: u8 = 159;
	pub const CMP_R32_M32: u8 = 160;
	pub const CMP_R64_M64: u8 = 161;
	pub const CMP_M8_R8: u8 = 162;
	pub const CMP_M16_R16: u8 = 163;
	pub const CMP_M32_R32: u8 = 164;
	pub const CMP_M64_R64: u8 = 165;
	pub const CMP_M8_IMM8: u8 = 166;
	pub const CMP_M16_IMM8: u8 = 167;
	pub const CMP_M16_IMM16: u8 = 168;
	pub const CMP_M32_IMM8: u8 = 169;
	pub const CMP_M32_IMM32: u8 = 170;
	pub const CMP_M64_IMM8: u8 = 171;
	pub const CMP_M64_IMM32: u8 = 172;

	pub const TEST_R8_M8: u8 = 173;
	pub const TEST_R16_M16: u8 = 174;
	pub const TEST_R32_M32: u8 = 175;
	pub const TEST_R64_M64: u8 = 176;
	pub const TEST_M8_R8: u8 = 177;
	pub const TEST_M16_R16: u8 = 178;
	pub const TEST_M32_R32: u8 = 179;
	pub const TEST_M64_R64: u8 = 180;
	pub const TEST_M8_IMM8: u8 = 181;
	pub const TEST_M16_IMM8: u8 = 182;
	pub const TEST_M16_IMM16: u8 = 183;
	pub const TEST_M32_IMM8: u8 = 184;
	pub const TEST_M32_IMM32: u8 = 185;
	pub const TEST_M64_IMM8: u8 = 186;
	pub const TEST_M64_IMM32: u8 = 187;
}

#[repr(C)]
pub struct MmioBenchmarkProtocol
{
	pub name: *const u8,
	pub name_len: usize,
	pub decode_fn: unsafe extern "efiapi" fn(bench_item: *mut MmioBenchItem, insn: *const u8, len: usize),
}

impl MmioBenchmarkProtocol
{
	/// # Safety
	/// If `name_len` is nonzero, `name` must be non-null and point to initialized bytes that remain readable and immutable for the returned reference's lifetime.
	pub unsafe fn name(&self) -> Result<&str, core::str::Utf8Error>
	{
		let name = if self.name_len == 0 { &[] } else { unsafe { core::slice::from_raw_parts(self.name, self.name_len) } };
		core::str::from_utf8(name)
	}
}

unsafe impl Send for MmioBenchmarkProtocol {}
unsafe impl Sync for MmioBenchmarkProtocol {}

struct UefiAllocator;

impl UefiAllocator
{
	const DEFAULT_ALIGNMENT: usize = 8;

	fn require_realign(layout: Layout) -> bool
	{
		layout.align() > Self::DEFAULT_ALIGNMENT
	}

	fn realign(ptr: *mut u8, align: usize) -> *mut *mut u8
	{
		let align_mask = !(align - 1);
		let mut q = ptr as usize;
		q &= align_mask;
		q += align;
		q as *mut *mut u8
	}

	/// ## Safety
	/// This function allocates memory not managed by RAII. You must `call_free` on your own!
	pub unsafe fn call_alloc(&self, size: usize) -> *mut u8
	{
		let bs = unsafe { &*BS_TABLE.load(Ordering::Relaxed) };
		let mut p: MaybeUninit<*mut c_void> = MaybeUninit::uninit();
		let st = unsafe { (bs.allocate_pool)(BOOT_SERVICES_DATA, size, p.as_mut_ptr()) };
		match st
		{
			Status::SUCCESS =>
			unsafe { p.assume_init().cast() },
			_ => null_mut(),
		}
	}

	/// ## Safety
	/// This function should only be used for memories not managed by RAII!
	pub unsafe fn call_free(&self, ptr: *mut u8)
	{
		unsafe {
			let bs = &*BS_TABLE.load(Ordering::Relaxed);
			(bs.free_pool)(ptr.cast());
		}
	}
}

unsafe impl GlobalAlloc for UefiAllocator
{
	unsafe fn alloc(&self, layout: Layout) -> *mut u8
	{
		if Self::require_realign(layout)
		{
			// Realignment is required. Allocate an extra alignment block to store the original pointer.
			let new_size = layout.size() + layout.align();
			let p = unsafe { self.call_alloc(new_size) };
			if p.is_null()
			{
				null_mut()
			}
			else
			{
				// Obtain an aligned pointer.
				let q = Self::realign(p, layout.align());
				unsafe {
					// Store the original pointer.
					q.sub(1).write(p);
				}
				q.cast()
			}
		}
		else
		{
			unsafe { self.call_alloc(layout.size()) }
		}
	}

	unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout)
	{
		if Self::require_realign(layout)
		{
			// The `ptr` is a realigned pointer.
			// Resolve the original pointer before freeing it.
			let q = ptr as *mut *mut u8;
			unsafe {
				let p = q.sub(1).read();
				self.call_free(p);
			}
		}
		else
		{
			unsafe {
				self.call_free(ptr);
			}
		}
	}
}

pub struct WString<A: Allocator = Global>(Vec<u16, A>);

impl WString<Global>
{
	pub fn with_capacity(capacity: usize) -> Self
	{
		Self(Vec::with_capacity(capacity))
	}
}

impl<A: Allocator> WString<A>
{
	pub fn with_capacity_in(capacity: usize, allocator: A) -> Self
	{
		Self(Vec::with_capacity_in(capacity, allocator))
	}
}

impl<A: Allocator> fmt::Write for WString<A>
{
	fn write_str(&mut self, s: &str) -> fmt::Result
	{
		for c in s.encode_utf16()
		{
			if c == b'\n' as u16
			{
				self.0.push(b'\r' as u16);
			}
			self.0.push(c);
		}
		Ok(())
	}
}

pub fn internal_print(args: fmt::Arguments)
{
	let mut w = WString::with_capacity(768);
	if fmt::write(&mut w, args).is_ok()
	{
		// Make sure it's null-terminated.
		w.0.push(0);
		unsafe {
			let stdout = &mut *STDOUT_PROTOCOL.load(Ordering::Relaxed);
			(stdout.output_string)(stdout, w.0.as_mut_ptr());
		}
	}
}

#[macro_export]
macro_rules! print
{
	($($arg:tt)*)=>
	{
		$crate::internal_print(format_args!($($arg)*))
	};
}

#[macro_export]
macro_rules! println
{
	()=>
	{
		$crate::print!("\n")
	};
	($($arg:tt)*)=>
	{
		$crate::print!("{}\n",format_args!($($arg)*))
	}
}

/// ## Safety
/// You must ensure the `handle` is a valid UEFI handle in memory.
pub unsafe fn handle_protocol<T>(handle: Handle, mut guid: Guid) -> Result<*mut T, Status>
{
	let bs = unsafe { &*BS_TABLE.load(Ordering::Relaxed) };
	let mut protocol: MaybeUninit<*mut T> = MaybeUninit::uninit();
	let st = unsafe { (bs.handle_protocol)(handle, &raw mut guid, protocol.as_mut_ptr().cast()) };
	if st.is_error() { Err(st) } else { Ok(unsafe { protocol.assume_init() }) }
}

/// ## Safety
/// You must ensure `protocol` points to a live [`MmioBenchmarkProtocol`] that remains valid and
/// `handle` points to a valid UEFI handle in memory.
pub unsafe fn install_protocol(protocol: *mut MmioBenchmarkProtocol, handle: *mut Handle) -> Status
{
	let mut guid = MMIO_BENCHMARK_PROTOCOL_GUID;
	unsafe {
		let bs = &*BS_TABLE.load(Ordering::Relaxed);
		(bs.install_protocol_interface)(handle, &raw mut guid, NATIVE_INTERFACE, protocol.cast())
	}
}

pub fn shutdown() -> !
{
	unsafe {
		let rt = &*RT_TABLE.load(Ordering::Relaxed);
		(rt.reset_system)(RESET_SHUTDOWN, Status::SUCCESS, 0, null_mut())
	}
	panic!("Unexpected control-flow after shutdown!");
}

/// ## Safety
/// You must ensure the arguments are directly from the UEFI Entry!
pub unsafe fn efi_init(image_handle: Handle, system_table: *mut SystemTable)
{
	unsafe {
		BS_TABLE.store((*system_table).boot_services, Ordering::Relaxed);
		RT_TABLE.store((*system_table).runtime_services, Ordering::Relaxed);
		STDOUT_PROTOCOL.store((*system_table).con_out, Ordering::Relaxed);
		IMAGE_INFO.store(handle_protocol(image_handle, loaded_image::PROTOCOL_GUID).unwrap(), Ordering::Relaxed);
	}
}

// Panic handler is required for no_std crates. But it is NOT FOR tests!
// Put it under non-test conditional-compilation, or otherwise
// the rust-analyzer of VSCode will report duplicate panic_impl.

#[cfg(not(test))]
#[allow(dead_code)]
mod panicking
{
	use core::panic::PanicInfo;

	#[panic_handler]
	fn panic(panic: &PanicInfo) -> !
	{
		println!("MMIO Benchmarker {}", panic);
		loop
		{}
	}
}
