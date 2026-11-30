use std::{env, path::PathBuf, process::Command};

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let python = if cfg!(windows) { "python" } else { "python3" };
	let status = Command::new(python)
		.args([
			"fadec/parseinstrs.py",
			"decode",
			"fadec/instrs.txt",
			out_dir.join("fadec-decode-public.inc").to_str().expect("Invalid OUT_DIR"),
			out_dir.join("fadec-decode-private.inc").to_str().expect("Invalid OUT_DIR"),
			"--64",
		])
		.current_dir(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"))
		.status()
		.expect("Failed to run Python to generate fadec decode tables");
	assert!(status.success(), "fadec decode table generation failed");

	let bindings = bindgen::Builder::default()
		.header("fadec/fadec.h")
		.clang_arg("-Ifadec")
		.clang_arg(format!("-I{}", out_dir.display()))
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^fd_decode$")
		.allowlist_type("^(FdInstr|FdOp|FdInstrType|FdOpType|FdRegType)$")
		.generate()
		.expect("Failed to generate fadec bindings");
	bindings.write_to_file(out_dir.join("fadec_bindings.rs")).expect("Failed to write fadec bindings");

	let mut build = cc::Build::new();
	build.file("fadec/decode.c").include("fadec").include(&out_dir).warnings(true);

	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		build.target("x86_64-pc-windows-msvc");
		build.compiler(env::var("FADEC_CC").unwrap_or_else(|_| "clang".to_owned()));
		build.archiver("llvm-ar");
	}

	build.compile("fadec");

	println!("cargo:rerun-if-changed=fadec/decode.c");
	println!("cargo:rerun-if-changed=fadec/fadec.h");
	println!("cargo:rerun-if-changed=fadec/instrs.txt");
	println!("cargo:rerun-if-changed=fadec/parseinstrs.py");
	println!("cargo:rerun-if-env-changed=FADEC_CC");
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
