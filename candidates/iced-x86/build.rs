fn main()
{
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
