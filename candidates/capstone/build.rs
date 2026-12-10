use std::{env, path::PathBuf};

const CAPSTONE_SOURCES: &[&str] = &[
	"cs.c",
	"Mapping.c",
	"MCInst.c",
	"MCInstrDesc.c",
	"MCInstPrinter.c",
	"MCRegisterInfo.c",
	"SStream.c",
	"utils.c",
	"arch/X86/X86Disassembler.c",
	"arch/X86/X86DisassemblerDecoder.c",
	"arch/X86/X86IntelInstPrinter.c",
	"arch/X86/X86InstPrinterCommon.c",
	"arch/X86/X86Mapping.c",
	"arch/X86/X86Module.c",
	"arch/X86/X86ATTInstPrinter.c",
];

fn main()
{
	let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is not set"));
	let bindings = bindgen::Builder::default()
		.header("capstone_bindings.h")
		.clang_arg("-Ibindgen_include")
		.clang_arg("-Icapstone/include")
		.clang_arg("-DCAPSTONE_HAS_X86")
		.clang_arg("-DCAPSTONE_DIET")
		.use_core()
		.prepend_enum_name(false)
		.layout_tests(false)
		.allowlist_function("^(cs_open|cs_close|cs_option|cs_malloc|cs_disasm_iter|capstone_bench_set_memory)$")
		.allowlist_type("^(csh|cs_arch|cs_mode|cs_opt_mem|cs_opt_type|cs_opt_value|cs_err|cs_insn|cs_detail|cs_x86|cs_x86_op|x86_op_type|x86_insn|x86_reg)$")
		.allowlist_var("^(CS_ARCH_X86|CS_MODE_64|CS_OPT_MEM|CS_OPT_DETAIL|CS_OPT_ON|X86_OP_(REG|IMM|MEM)|X86_INS_(MOV|MOVZX|MOVSX|MOVSXD|XCHG|CMPXCHG|CMPXCHG8B|CMPXCHG16B|ADD|ADC|SUB|SBB|AND|OR|XOR|CMP|TEST|INC|DEC|NEG|NOT)|X86_REG_.*)$")
		.parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
		.generate()
		.expect("Failed to generate Capstone bindings");
	bindings.write_to_file(out_dir.join("capstone_bindings.rs")).expect("Failed to write Capstone bindings");

	let mut build = cc::Build::new();
	build
		.include("capstone")
		.include("capstone/include")
		.include("capstone/arch/X86")
		.define("CAPSTONE_HAS_X86", None)
		.define("CAPSTONE_DIET", None)
		.define("printf", Some("capstone_bench_printf"))
		.define("fprintf", Some("capstone_bench_fprintf"))
		.define("_NO_CRT_STDIO_INLINE", None)
		.define("_ACRTIMP", Some(""))
		.define("_CRT_SECURE_NO_WARNINGS", None)
		.define("NDEBUG", None)
		.flag("-Wno-ignored-qualifiers")
		.flag("-Wno-sign-compare")
		.flag("-Wno-unused-function")
		.flag("-Wno-missing-field-initializers")
		.warnings(true);

	for source in CAPSTONE_SOURCES
	{
		let path = PathBuf::from("capstone").join(source);
		println!("cargo:rerun-if-changed={}", path.display());
		build.file(path);
	}
	build.file("capstone_memory.c");

	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		build.target("x86_64-pc-windows-msvc");
		build.compiler(env::var("CAPSTONE_CC").unwrap_or_else(|_| "clang-cl".to_owned()));
		build.archiver("llvm-ar");
		build.flag("/GS-").flag("-fno-builtin");
		if !cfg!(windows)
		{
			// Cross-compiling from a non-Windows host provides no MSVC CRT headers.
			build.include("uefi_include");
		}
	}
	build.compile("capstone");

	let mut stdio = cc::Build::new();
	stdio.file("capstone_stdio.c").define("_NO_CRT_STDIO_INLINE", None).warnings(true);
	if env::var("TARGET").as_deref() == Ok("x86_64-unknown-uefi")
	{
		stdio.target("x86_64-pc-windows-msvc");
		stdio.compiler(env::var("CAPSTONE_CC").unwrap_or_else(|_| "clang-cl".to_owned()));
		stdio.archiver("llvm-ar");
		stdio.flag("/GS-");
		if !cfg!(windows)
		{
			stdio.include("uefi_include");
		}
	}
	stdio.compile("capstone_stdio");

	println!("cargo:rerun-if-changed=capstone_bindings.h");
	println!("cargo:rerun-if-changed=capstone_memory.c");
	println!("cargo:rerun-if-changed=capstone_stdio.c");
	println!("cargo:rerun-if-changed=uefi_include");
	println!("cargo:rerun-if-changed=capstone/include");
	println!("cargo:rerun-if-changed=capstone/arch/X86");
	println!("cargo:rerun-if-env-changed=CAPSTONE_CC");
	println!("cargo:rustc-link-arg=/SUBSYSTEM:EFI_BOOT_SERVICE_DRIVER");
}
