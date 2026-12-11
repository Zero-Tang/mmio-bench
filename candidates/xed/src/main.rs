#![no_std]
#![no_main]

mod bindings
{
	#![allow(clippy::all, dead_code, non_camel_case_types, non_snake_case, non_upper_case_globals, unused_imports)]
	include!(concat!(env!("OUT_DIR"), "/xed_bindings.rs"));
}
mod decoder;

use core::{
	ffi::{c_char, c_int, c_void},
	ptr::null_mut,
};

use common::{MmioBenchItem, MmioBenchmarkProtocol, efi_init, install_protocol, println};
use r_efi::efi::{Handle, Status, SystemTable};

const BENCH_NAME: &str = "xed";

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
	decoder::init();
	let status = unsafe { install_protocol(&raw mut MMIO_BENCHMARK_PROTOCOL, &raw mut MMIO_BENCHMARK_HANDLE) };
	if status != Status::SUCCESS
	{
		println!("Failed to install protocol! Status: {status}");
	}
	status
}
