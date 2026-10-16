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
	efi::{BOOT_SERVICES_DATA, BootServices, Handle, RESET_SHUTDOWN, RuntimeServices, Status, SystemTable},
	protocols::simple_text_output,
};

extern crate alloc;

pub static STDOUT_PROTOCOL: AtomicPtr<simple_text_output::Protocol> = AtomicPtr::new(null_mut());
pub static BS_TABLE: AtomicPtr<BootServices> = AtomicPtr::new(null_mut());
pub static RT_TABLE: AtomicPtr<RuntimeServices> = AtomicPtr::new(null_mut());
#[global_allocator]
static UEFI_ALLOCATOR: UefiAllocator = UefiAllocator;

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
pub unsafe fn efi_init(_image_handle: Handle, system_table: *mut SystemTable)
{
	unsafe {
		BS_TABLE.store((*system_table).boot_services, Ordering::Relaxed);
		RT_TABLE.store((*system_table).runtime_services, Ordering::Relaxed);
		STDOUT_PROTOCOL.store((*system_table).con_out, Ordering::Relaxed);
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
