#![no_std]
#![no_main]

extern crate alloc;

mod bindings
{
	#![allow(
		clippy::all,
		dead_code,
		non_camel_case_types,
		non_snake_case,
		non_upper_case_globals,
		unused_imports,
		unsafe_op_in_unsafe_fn
	)]
	include!(concat!(env!("OUT_DIR"), "/capstone_bindings.rs"));
}
mod decoder;

use alloc::alloc::{alloc, dealloc};
use core::{
	alloc::Layout,
	ffi::{c_char, c_int, c_void},
	ptr::null_mut,
};

use common::{MmioBenchItem, MmioBenchmarkProtocol, efi_init, install_protocol, println};
use r_efi::efi::{Handle, Status, SystemTable};

const BENCH_NAME: &str = "capstone";
const ALLOCATION_HEADER_SIZE: usize = 16;
const ALLOCATION_ALIGNMENT: usize = 16;

fn allocation_layout(size: usize) -> Option<Layout>
{
	size.max(1).checked_add(ALLOCATION_HEADER_SIZE).and_then(|size| Layout::from_size_align(size, ALLOCATION_ALIGNMENT).ok())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn capstone_bench_malloc(size: usize) -> *mut c_void
{
	let Some(layout) = allocation_layout(size)
	else
	{
		return null_mut();
	};
	let allocation = unsafe { alloc(layout) };
	if allocation.is_null()
	{
		return null_mut();
	}
	unsafe {
		allocation.cast::<usize>().write(size);
		allocation.add(ALLOCATION_HEADER_SIZE).cast()
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn capstone_bench_calloc(count: usize, size: usize) -> *mut c_void
{
	let Some(size) = count.checked_mul(size)
	else
	{
		return null_mut();
	};
	let allocation = unsafe { capstone_bench_malloc(size) }.cast::<u8>();
	if !allocation.is_null()
	{
		unsafe { core::ptr::write_bytes(allocation, 0, size) };
	}
	allocation.cast()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn capstone_bench_realloc(ptr: *mut c_void, size: usize) -> *mut c_void
{
	if ptr.is_null()
	{
		return unsafe { capstone_bench_malloc(size) };
	}
	if size == 0
	{
		unsafe { capstone_bench_free(ptr) };
		return null_mut();
	}

	let old_allocation = unsafe { ptr.cast::<u8>().sub(ALLOCATION_HEADER_SIZE) };
	let old_size = unsafe { old_allocation.cast::<usize>().read() };
	let new_ptr = unsafe { capstone_bench_malloc(size) };
	if new_ptr.is_null()
	{
		return null_mut();
	}
	unsafe {
		core::ptr::copy_nonoverlapping(ptr.cast::<u8>(), new_ptr.cast::<u8>(), old_size.min(size));
		capstone_bench_free(ptr);
	}
	new_ptr
}

#[unsafe(no_mangle)]
unsafe extern "C" fn capstone_bench_free(ptr: *mut c_void)
{
	if ptr.is_null()
	{
		return;
	}
	let allocation = unsafe { ptr.cast::<u8>().sub(ALLOCATION_HEADER_SIZE) };
	let size = unsafe { allocation.cast::<usize>().read() };
	if let Some(layout) = allocation_layout(size)
	{
		unsafe { dealloc(allocation, layout) };
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memcpy(destination: *mut c_void, source: *const c_void, size: usize) -> *mut c_void
{
	for index in 0..size
	{
		let byte = unsafe { core::ptr::read_volatile(source.cast::<u8>().add(index)) };
		unsafe { core::ptr::write_volatile(destination.cast::<u8>().add(index), byte) };
	}
	destination
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memmove(destination: *mut c_void, source: *const c_void, size: usize) -> *mut c_void
{
	let destination_address = destination as usize;
	let source_address = source as usize;
	if destination_address <= source_address || destination_address >= source_address.saturating_add(size)
	{
		unsafe { memcpy(destination, source, size) };
	}
	else
	{
		for index in (0..size).rev()
		{
			let byte = unsafe { core::ptr::read_volatile(source.cast::<u8>().add(index)) };
			unsafe { core::ptr::write_volatile(destination.cast::<u8>().add(index), byte) };
		}
	}
	destination
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memset(destination: *mut c_void, value: c_int, size: usize) -> *mut c_void
{
	for index in 0..size
	{
		unsafe { core::ptr::write_volatile(destination.cast::<u8>().add(index), value as u8) };
	}
	destination
}

#[unsafe(no_mangle)]
unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, size: usize) -> c_int
{
	for index in 0..size
	{
		let left = unsafe { core::ptr::read_volatile(left.cast::<u8>().add(index)) };
		let right = unsafe { core::ptr::read_volatile(right.cast::<u8>().add(index)) };
		if left != right
		{
			return c_int::from(left) - c_int::from(right);
		}
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strlen(string: *const c_char) -> usize
{
	let mut length = 0;
	while unsafe { core::ptr::read_volatile(string.add(length)) } != 0
	{
		length += 1;
	}
	length
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strcmp(left: *const c_char, right: *const c_char) -> c_int
{
	let mut index = 0;
	loop
	{
		let left_byte = unsafe { core::ptr::read_volatile(left.add(index)) } as u8;
		let right_byte = unsafe { core::ptr::read_volatile(right.add(index)) } as u8;
		if left_byte != right_byte || left_byte == 0
		{
			return c_int::from(left_byte) - c_int::from(right_byte);
		}
		index += 1;
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncmp(left: *const c_char, right: *const c_char, size: usize) -> c_int
{
	for index in 0..size
	{
		let left_byte = unsafe { core::ptr::read_volatile(left.add(index)) } as u8;
		let right_byte = unsafe { core::ptr::read_volatile(right.add(index)) } as u8;
		if left_byte != right_byte || left_byte == 0
		{
			return c_int::from(left_byte) - c_int::from(right_byte);
		}
	}
	0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strchr(string: *const c_char, value: c_int) -> *mut c_char
{
	let value = value as u8;
	let mut index = 0;
	loop
	{
		let byte = unsafe { core::ptr::read_volatile(string.add(index)) } as u8;
		if byte == value
		{
			return string.wrapping_add(index).cast_mut();
		}
		if byte == 0
		{
			return null_mut();
		}
		index += 1;
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strrchr(string: *const c_char, value: c_int) -> *mut c_char
{
	let value = value as u8;
	let mut result = null_mut();
	let mut index = 0;
	loop
	{
		let byte = unsafe { core::ptr::read_volatile(string.add(index)) } as u8;
		if byte == value
		{
			result = string.wrapping_add(index).cast_mut();
		}
		if byte == 0
		{
			return result;
		}
		index += 1;
	}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncpy(destination: *mut c_char, source: *const c_char, size: usize) -> *mut c_char
{
	let mut index = 0;
	while index < size
	{
		let byte = unsafe { core::ptr::read_volatile(source.add(index)) };
		unsafe { core::ptr::write_volatile(destination.add(index), byte) };
		index += 1;
		if byte == 0
		{
			break;
		}
	}
	while index < size
	{
		unsafe { core::ptr::write_volatile(destination.add(index), 0) };
		index += 1;
	}
	destination
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncat(destination: *mut c_char, source: *const c_char, size: usize) -> *mut c_char
{
	let mut destination_length = 0;
	while unsafe { core::ptr::read_volatile(destination.add(destination_length)) } != 0
	{
		destination_length += 1;
	}
	let mut copied = 0;
	while copied < size
	{
		let byte = unsafe { core::ptr::read_volatile(source.add(copied)) };
		if byte == 0
		{
			break;
		}
		unsafe { core::ptr::write_volatile(destination.add(destination_length + copied), byte) };
		copied += 1;
	}
	unsafe { core::ptr::write_volatile(destination.add(destination_length + copied), 0) };
	destination
}

#[unsafe(no_mangle)]
extern "C" fn tolower(value: c_int) -> c_int
{
	if (c_int::from(b'A')..=c_int::from(b'Z')).contains(&value) { value + 32 } else { value }
}

unsafe extern "efiapi" fn decode(bench_item: *mut MmioBenchItem, insn: *const u8, len: usize)
{
	if bench_item.is_null()
	{
		return;
	}
	let item = unsafe { &mut *bench_item };
	item.insn_len = 0;
	item.mnemonic = 0;
	item.op_class = 0;
	item.op_index = 0;

	if insn.is_null() || len == 0
	{
		return;
	}
	let bytes = unsafe { core::slice::from_raw_parts(insn, len.min(15)) };
	decoder::decode(item, bytes);
}

static mut MMIO_BENCHMARK_PROTOCOL: MmioBenchmarkProtocol =
	MmioBenchmarkProtocol { name: BENCH_NAME.as_ptr(), name_len: BENCH_NAME.len(), decode_fn: decode };
static mut MMIO_BENCHMARK_HANDLE: Handle = null_mut();

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image_handle: Handle, system_table: *mut SystemTable) -> Status
{
	unsafe {
		efi_init(image_handle, system_table);
	}
	if let Err(error) = decoder::init()
	{
		println!("Failed to initialize Capstone: {error}");
		return Status::LOAD_ERROR;
	}
	let status = unsafe { install_protocol(&raw mut MMIO_BENCHMARK_PROTOCOL, &raw mut MMIO_BENCHMARK_HANDLE) };
	if status != Status::SUCCESS
	{
		println!("Failed to install protocol! Status: {status}");
	}
	status
}
