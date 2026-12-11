#![no_std]
#![no_main]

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
	include!(concat!(env!("OUT_DIR"), "/bddisasm_bindings.rs"));
}
mod decoder;

use core::{ffi::c_void, ptr::null_mut};

use common::{MmioBenchItem, MmioBenchmarkProtocol, efi_init, install_protocol, println};
use r_efi::efi::{Handle, Status, SystemTable};

const BENCH_NAME: &str = "bddisasm";

#[unsafe(no_mangle)]
unsafe extern "C" fn nd_memset(destination: *mut c_void, byte: i32, size: usize) -> *mut c_void
{
	unsafe {
		core::ptr::write_bytes(destination.cast::<u8>(), byte as u8, size);
	}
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
	let status = unsafe { install_protocol(&raw mut MMIO_BENCHMARK_PROTOCOL, &raw mut MMIO_BENCHMARK_HANDLE) };
	if status != Status::SUCCESS
	{
		println!("Failed to install protocol! Status: {status}");
	}
	Status::SUCCESS
}
