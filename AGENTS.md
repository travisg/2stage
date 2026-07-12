# Agent Guide: 2stage CPU Project

Welcome! This file serves as a map and technical orientation for any AI agent or model developer working on the **2stage** project.

---

## 1. Project Overview & System Architecture

This project implements a simple **2-stage pipelined CPU in Verilog** (using fetch and execute/writeback stages) with the following features:
- **Data/Address width**: 16-bit word-addressed memory bus.
- **Register File**: 8 general-purpose registers (`r0` through `r7`). `r0` is hardwired to zero (writes are discarded).
- **Special Registers**: `pc` (program counter, special reg 0), `lr` (link register, special reg 1), `sp` (stack pointer, special reg 2), and `cr` (condition/control register, special reg 3).
- **Flags**: NZCV (Negative, Zero, Carry, Overflow) condition flags in the `cr` register.
- **Assembler**: A custom Rust-based assembler that parses assembly source code (with preprocessing via standard `cpp`) and emits raw binary or hex representations.
- **Simulation**: Verilator-based simulator/testbench with trace generation (`.vcd` waveforms).

---

## 2. Codebase Directory Map

Click the links below to explore the core components of the project:

### Specifications & Design Documents
- [isa.txt](isa.txt): The authoritative Instruction Set Architecture specification, detailed opcode bits, addressing modes, and pseudoinstructions.
- [isa-critique.md](isa-critique.md): Design-level review of the ISA, including stack pointer addressing limitations, opcode table layout, and expansion capabilities.
- [problems.md](problems.md): Documented RTL bugs, instruction/assembler flaws, and unimplemented specs.

### Verilog RTL (CPU & Testbench)
- [rtl/cpu.v](rtl/cpu.v): Main CPU core pipeline implementation (Fetch and Execute stages).
- [rtl/alu.v](rtl/alu.v): Arithmetic Logic Unit (adds, subtracts, logical operations, rotates/shifts).
- [rtl/regfile.v](rtl/regfile.v): General purpose and special register files.
- [rtl/memory.v](rtl/memory.v): Simulator RAM memory module.
- [rtl/sim.v](rtl/sim.v) & [rtl/dpi_memory.v](rtl/dpi_memory.v): Simulation-specific Verilog wrappers.

### Rust Assembler
- [asm/Cargo.toml](asm/Cargo.toml): Assembler project configuration.
- [asm/src/main.rs](asm/src/main.rs): Entrypoint of the assembler. Invokes the `cpp` preprocessor first.
- [asm/src/parser.rs](asm/src/parser.rs): Syntax parsing implementation using Chumsky.
- [asm/src/codegen.rs](asm/src/codegen.rs): Binary and hex file generation passes (fixup/label resolution).
- [asm/src/isa.rs](asm/src/isa.rs): Mapping from instructions to binary encoding definitions.

### Rust Emulator
- [emu/Cargo.toml](emu/Cargo.toml): Emulator project configuration.
- [emu/src/main.rs](emu/src/main.rs): Entrypoint for loading `.bin` files and running the emulator.
- [emu/src/cpu.rs](emu/src/cpu.rs): CPU execution engine modeling the 2-stage pipeline behavior.
- [emu/src/decode.rs](emu/src/decode.rs): 16-bit ISA instruction parsing.
- [emu/src/bus.rs](emu/src/bus.rs): Memory map and I/O bus simulator (e.g. UART).

### Assembly Code Sources
- [src/test.asm](src/test.asm): Main unit test suite assembly program.
- [src/clearmem.asm](src/clearmem.asm): Memory-clearing utility program.
- [src/uart.asm](src/uart.asm): UART serial driver routines.

### Hardwiring / FPGA programmer
- [arduino/TwoStage_ESP/TwoStage_ESP.ino](arduino/TwoStage_ESP/TwoStage_ESP.ino): ESP32/ESP8266 interface sketch used for loading binary code and interacting with the FPGA board.

---

## 3. Workflow & Key Development Commands

Build targets are managed using makefiles. Run these commands from the root directory or respective subdirectories:

- **Build Everything**:
  ```bash
  make
  ```
  *(Compiles the Rust assembler in release mode, generates the hex/bin files for assembly programs, and verilates/builds the testbench and simulator).*

- **Build/Run Tests & View Waves**:
  ```bash
  # Compile testbench and simulator
  make -C rtl

  # Run the Verilator simulation with test.hex loaded
  make -C rtl sim

  # Run simulation and dump a waveform trace (generates rtl/build/trace.vcd)
  make -C rtl vcd

  # Open the waveform in GTKWave (requires graphic/X11 environment)
  make -C rtl wave
  ```

- **Rebuild Assembler**:
  ```bash
  make -C asm
  ```

- **Recompile Assembly Programs**:
  ```bash
  make -C src
  ```

---

## 4. Commit Message Style Guide

When committing changes to this repository, prefix the commit message with a bracketed topic matching the modified component(s), for example:
- `[isa]` for ISA design/documentation changes
- `[asm]` for Rust assembler changes
- `[rtl]` for Verilog pipeline changes
- `[arduino]` for FPGA/Arduino code changes
- `[docs]` or `[AGENT]` for agent guide/documentation changes

Multiple prefixes can be combined if a change spans multiple components, e.g., `[isa][asm] message`.