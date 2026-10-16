#![no_std]
#![no_main]

use common::{efi_init, println, shutdown};
use r_efi::efi::{Handle, Status, SystemTable};

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image_handle: Handle, system_table: *mut SystemTable) -> Status
{
	unsafe {
		efi_init(image_handle, system_table);
	}
	println!("Hello, world!");
	shutdown();
}
