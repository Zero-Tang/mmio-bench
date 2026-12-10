# MMIO Instruction Decoder Benchmark
This repository contains the benchmarking framework for decoding x86 instructions commonly used for MMIO.

## Candidate Requirement
A valid candidate for benchmarking must satisfy the following requirements:

- Can decode x86 instructions commonly used for MMIO and provide sufficient information in order to emulate MMIO operations.
  + Provides instruction length and what operands are the source and destination of MMIO.
  + Does not need to be able to decode all known x86 instructions.
  + Able to decode miscellaneous instructions related to hypervisor.
- Has minimal or even zero dependency so that it can be used in baremetal environment such as UEFI.
  + If it is very arduous to port the candidate decoder in order to run on UEFI, it is not a valid candidate.
  + OS-specific dependency is not tolerable unless it could be workarounded.
  + LibC dependency is tolerable if it is minimal.

## Candidates
- `yaxpeax` (`bench-yaxpeax`)
- `iced-x86` (`bench-iced-x86`)
- `fadec` (`bench-fadec`)
- `zydis` (`bench-zydis`)
- `distorm` (`bench-distorm`)
- `bddisasm` (`bench-bddisasm`)
- `capstone` (`bench-capstone`)
- `xed` (`bench-xed`)

The fadec, Zydis, distorm, bddisasm, Capstone, and XED candidates use Git submodules and generate Rust bindings with bindgen at build time. XED also requires its mbuild submodule and Python 3.9 or newer. Initialize all submodules; building requires Python 3, libclang for bindgen, and Clang/LLVM (`clang-cl` and `llvm-ar` on Windows) for the UEFI C libraries:

```sh
git submodule update --init --recursive
```

## Benchmarking
The benchmarking process will be running in baremetal UEFI environment with interrupts disabled.

The benchmarking machine must support the `rdrand` instruction in order to generate random numbers.

## Contribution
If you feel like if the benchmark for a specific decoder did not reach its full potential or if it is treated unfairly, I'd be happy to accept PRs with improvements!

## License
This repository is licensed under the MIT License.
