use std::{env, path::PathBuf};

const ZYDIS_SOURCES: &[&str] = &[
	"src/MetaInfo.c",
	"src/Mnemonic.c",
	"src/Register.c",
	"src/SharedData.c",
	"src/String.c",
	"src/Utils.c",
	"src/Zydis.c",
	"src/Decoder.c",
	"src/DecoderData.c",
];

const ZYCORE_SOURCES: &[&str] = &[
	"src/API/Memory.c",
	"src/API/Process.c",
	"src/API/Synchronization.c",
	"src/API/Terminal.c",
	"src/API/Thread.c",
	"src/Allocator.c",
	"src/ArgParse.c",
	"src/Bitset.c",
	"src/Format.c",
	"src/List.c",
	"src/String.c",
	"src/Vector.c",
	"src/Zycore.c",
];

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let zydis_include = PathBuf::from("zydis/include");
	let zycore_include = PathBuf::from("zydis/dependencies/zycore/include");
	let bindings = bindgen::Builder::default()
		.header("zydis/include/Zydis/Decoder.h")
		.clang_arg(format!("-I{}", zydis_include.display()))
		.clang_arg(format!("-I{}", zycore_include.display()))
		.clang_arg("-DZYDIS_STATIC_BUILD")
		.clang_arg("-DZYCORE_STATIC_BUILD")
		.clang_arg("-DZYDIS_DISABLE_ENCODER")
		.clang_arg("-DZYDIS_DISABLE_FORMATTER")
		.clang_arg("-DZYDIS_DISABLE_SEGMENT")
		.clang_arg("-DZYAN_NO_LIBC")
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^Zydis(DecoderInit|DecoderDecodeFull|RegisterGetClass|RegisterGetId)$")
		.allowlist_type("^Zydis.*$")
		.allowlist_var("^ZYDIS_MAX_OPERAND_COUNT$")
		.parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
		.generate()
		.expect("Failed to generate Zydis bindings");
	bindings.write_to_file(out_dir.join("zydis_bindings.rs")).expect("Failed to write Zydis bindings");

	let mut build = cc::Build::new();
	build
		.include(&zydis_include)
		.include("zydis/src")
		.include(&zycore_include)
		.include("zydis/dependencies/zycore/src")
		.define("ZYDIS_STATIC_BUILD", None)
		.define("ZYCORE_STATIC_BUILD", None)
		.define("ZYDIS_DISABLE_ENCODER", None)
		.define("ZYDIS_DISABLE_FORMATTER", None)
		.define("ZYDIS_DISABLE_SEGMENT", None)
		.define("ZYAN_NO_LIBC", None)
		.warnings(true);

	for source in ZYDIS_SOURCES
	{
		let path = PathBuf::from("zydis").join(source);
		println!("cargo:rerun-if-changed={}", path.display());
		build.file(path);
	}
	for source in ZYCORE_SOURCES
	{
		let path = PathBuf::from("zydis/dependencies/zycore").join(source);
		println!("cargo:rerun-if-changed={}", path.display());
		build.file(path);
	}

	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		build.target("x86_64-pc-windows-msvc");
		build.compiler(env::var("ZYDIS_CC").unwrap_or_else(|_| "clang".to_owned()));
		build.archiver("llvm-ar");
	}
	build.compile("zydis");

	println!("cargo:rerun-if-changed=zydis/include/Zydis/Decoder.h");
	println!("cargo:rerun-if-changed=zydis/include");
	println!("cargo:rerun-if-changed=zydis/src");
	println!("cargo:rerun-if-changed=zydis/dependencies/zycore/include");
	println!("cargo:rerun-if-changed=zydis/dependencies/zycore/src");
	println!("cargo:rerun-if-env-changed=ZYDIS_CC");
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
