use std::{
	env,
	path::{Path, PathBuf},
	process::Command,
};

fn build_xed(out_dir: &Path, target: &str, compiler: &str, archiver: &str, python: &str)
{
	let build_dir = out_dir.join("xed-build");
	let uefi_include_dir = env::current_dir().expect("Failed to determine the candidate directory").join("uefi_include");
	let mut command = Command::new(python);
	command
		.current_dir("xed")
		.arg("mfile.py")
		.arg(format!("--build-dir={}", build_dir.display()))
		.arg("--no-encoder")
		.arg("--no-api-check")
		.arg("--no-mscrt")
		.arg("--limit-strings")
		.arg("--security-level=1")
		.arg("--compiler=clang")
		.arg(format!("--cc={compiler}"))
		.arg(format!("--ar={archiver}"))
		.arg("--extra-ccflags=/GS-")
		.arg("--no-werror")
		.arg("--silent");
	if target == "x86_64-unknown-uefi"
	{
		command.arg("--host-os=win");
		if !cfg!(windows)
		{
			command.arg(format!("--extra-ccflags=/I{}", uefi_include_dir.display()));
		}
	}
	let status = command.status().expect("Failed to run Intel XED build script");
	assert!(status.success(), "Intel XED build script failed");

	let archive_name = if cfg!(windows) { "xed.lib" } else { "libxed.a" };
	assert!(build_dir.join(archive_name).is_file(), "Intel XED did not produce {archive_name}");
}

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let target = env::var("TARGET").expect("TARGET is not set");
	let is_msvc = target.contains("windows-msvc") || target == "x86_64-unknown-uefi";
	let compiler = env::var("XED_CC").unwrap_or_else(|_| if is_msvc { "clang-cl" } else { "clang" }.to_owned());
	let archiver = env::var("XED_AR").unwrap_or_else(|_| "llvm-ar".to_owned());
	let python = env::var("XED_PYTHON").unwrap_or_else(|_| if cfg!(windows) { "python" } else { "python3" }.to_owned());
	let xed_build_dir = out_dir.join("xed-build");

	build_xed(&out_dir, &target, &compiler, &archiver, &python);

	let bindings = bindgen::Builder::default()
		.header("xed_bindings.h")
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^xed_bench_.*$")
		.allowlist_type("^xed_bench_(operand|instruction)_t$")
		.allowlist_var("^XED_BENCH_.*$")
		.parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
		.generate()
		.expect("Failed to generate Intel XED bindings");
	bindings.write_to_file(out_dir.join("xed_bindings.rs")).expect("Failed to write Intel XED bindings");

	let include_dir = xed_build_dir.join("wkit").join("include").join("xed");
	let mut bridge = cc::Build::new();
	bridge.file("xed_bridge.c").include(&include_dir).warnings(true);
	if is_msvc
	{
		bridge
			.file("xed_uefi.c")
			.target("x86_64-pc-windows-msvc")
			.compiler(&compiler)
			.archiver(&archiver)
			.define("_ACRTIMP", Some(""))
			.define("_CRTIMP", Some(""))
			.flag("/GS-")
			.flag("-fno-builtin");
		if !cfg!(windows)
		{
			bridge.include("uefi_include").define("MMIO_BENCH_UEFI_FREESTANDING", None);
		}
	}
	bridge.compile("xed_bridge");

	let archive_name = if cfg!(windows) { "xed.lib" } else { "libxed.a" };
	println!("cargo:rustc-link-arg={}", xed_build_dir.join(archive_name).display());
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
	println!("cargo:rerun-if-changed=xed_bindings.h");
	println!("cargo:rerun-if-changed=xed_bridge.c");
	println!("cargo:rerun-if-changed=xed_uefi.c");
	println!("cargo:rerun-if-changed=uefi_include");
	println!("cargo:rerun-if-changed=xed");
	println!("cargo:rerun-if-changed=mbuild");
	println!("cargo:rerun-if-env-changed=XED_CC");
	println!("cargo:rerun-if-env-changed=XED_AR");
	println!("cargo:rerun-if-env-changed=XED_PYTHON");
}
