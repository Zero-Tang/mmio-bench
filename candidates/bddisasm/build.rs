use std::{env, path::PathBuf};

const BDDISASM_SOURCES: &[&str] =
	&["bddisasm_crt.c", "bdx86_decoder.c", "bdx86_formatter.c", "bdx86_helpers.c", "bdx86_idbe.c", "bdx86_operand.c"];

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let bindings = bindgen::Builder::default()
		.header("bddisasm_bindings.h")
		.clang_arg("-Ibddisasm/inc")
		.clang_arg("-Ibddisasm/bddisasm/include")
		.clang_arg("-DBDDISASM_NO_FORMAT")
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^NdDecodeEx$")
		.allowlist_type("^(INSTRUX|ND_.*)$")
		.allowlist_var("^(ND_CODE_64|ND_DATA_64)$")
		.parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
		.generate()
		.expect("Failed to generate bddisasm bindings");
	bindings.write_to_file(out_dir.join("bddisasm_bindings.rs")).expect("Failed to write bddisasm bindings");

	let mut build = cc::Build::new();
	build.include("bddisasm/inc").include("bddisasm/bddisasm/include").define("BDDISASM_NO_FORMAT", None).warnings(true);

	for source in BDDISASM_SOURCES
	{
		let path = PathBuf::from("bddisasm/bddisasm").join(source);
		println!("cargo:rerun-if-changed={}", path.display());
		build.file(path);
	}

	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		build.target("x86_64-pc-windows-msvc");
		build.compiler(env::var("BDDISASM_CC").unwrap_or_else(|_| "clang-cl".to_owned()));
		build.archiver("llvm-ar");
		build.flag("/GS-").flag("-Wno-incompatible-pointer-types-discards-qualifiers");
	}
	build.compile("bddisasm");

	println!("cargo:rerun-if-changed=bddisasm_bindings.h");
	println!("cargo:rerun-if-changed=bddisasm/inc");
	println!("cargo:rerun-if-changed=bddisasm/bddisasm");
	println!("cargo:rerun-if-env-changed=BDDISASM_CC");
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
