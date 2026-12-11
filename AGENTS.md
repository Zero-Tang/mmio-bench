# Project Agents Configuration

This file provides context, tech stack rules, and run commands for AI coding assistants. \
Do not modify this structure without updating the project guidelines.

## Project & Tech Stack Context

- **Project Name**: MMIO-Bench (Benchmarking framework for x86 instruction decoders in terms of MMIO Emulation scenario).
- **Primary Stack**:
	* Rust 2024 (Most of the codes in the workspace)
	* Python (Scripts for building and testing MMIO-Bench)
	* C (Some decoders may be written in C)

## Critical Terminal Commands
At the repository root, the following commands are available:
- **Build**: `python make.py`
- **Test**:
	* For Windows, it must be run in WSL2: `wsl -- python3 run.py`
	* For Linux: `python3 run.py`
- **Clippy**: `cargo clippy --all --target x86_64-unknown-uefi` (No errors, no warnings)
- **Reformat**: `cargo fmt` (Must be done before completing the reply).

If the environment is Linux, you might need to invoke `python3` instead of `python`.
