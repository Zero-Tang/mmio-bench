use std::{env, path::PathBuf};

const DISTORM_SOURCES: &[&str] =
	&["distorm.c", "decoder.c", "instructions.c", "insts.c", "mnemonics.c", "operands.c", "prefix.c", "textdefs.c"];

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let bindings = bindgen::Builder::default()
		.header("distorm_bindings.h")
		.clang_arg("-Idistorm/include")
		.clang_arg("-DDISTORM_LIGHT")
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^distorm_decompose64$")
		.allowlist_type("^(_CodeInfo|_DInst|_Operand|_Value|_DecodeType|_DecodeResult|_OperandType|_InstructionType)$")
		.allowlist_var("^(DF_NONE|SREGS_BASE|REGS64_BASE|REGS32_BASE|REGS16_BASE|REGS8_BASE|REGS8_REX_BASE)$")
		.parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
		.generate()
		.expect("Failed to generate distorm bindings");
	bindings.write_to_file(out_dir.join("distorm_bindings.rs")).expect("Failed to write distorm bindings");

	let mut build = cc::Build::new();
	build.include("distorm/include").include("distorm/src").define("DISTORM_LIGHT", None).warnings(true);

	for source in DISTORM_SOURCES
	{
		let path = PathBuf::from("distorm/src").join(source);
		println!("cargo:rerun-if-changed={}", path.display());
		build.file(path);
	}

	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		build.include("uefi_include");
		build.target("x86_64-pc-windows-msvc");
		build.compiler(env::var("DISTORM_CC").unwrap_or_else(|_| "clang-cl".to_owned()));
		build.archiver("llvm-ar");
		build.flag("/GS-").flag("-Wno-unused-value");
	}
	build.compile("distorm");

	println!("cargo:rerun-if-changed=distorm_bindings.h");
	println!("cargo:rerun-if-changed=distorm/include");
	println!("cargo:rerun-if-changed=distorm/src");
	println!("cargo:rerun-if-changed=uefi_include");
	println!("cargo:rerun-if-env-changed=DISTORM_CC");
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
