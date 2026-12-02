# Agent Guide: 2stage CPU Project

Welcome! This file serves as a map and technical orientation for any AI agent or model developer working on the **2stage** project.

---

## 1. Project Overview & System Architecture

This project implements a simple **2-stage pipelined CPU** (fetch and execute/writeback stages) with three parallel implementations of the same ISA:

- **`rtl/`** — Verilog RTL, simulated with Verilator, deployed to an Altera DE2-115 (`rtl/de2-115/`, Quartus 22.1) and a Digilent Nexys A7-100T (`rtl/nexsys-a7/`, Vivado 2025.1)
- **`emu/`** — Rust cycle-oriented emulator
- **`arduino/`** — ESP32/ESP8266 sketch for loading binaries into the FPGA (contains its own small emulator)

plus **`asm/`**, a custom Rust assembler, and **`src/`**, assembly programs.

**Current development phase**: `isa.txt` is the specification; the Rust assembler, the Rust emulator and the Verilog RTL all implement it and are kept in sync (`make test`, `cd emu && cargo test`, `make -C rtl check`). The Arduino sketch's built-in emulator still implements the pre-revision ISA and is fixed up separately; don't treat its mismatches as bugs to fix now. See [rtl/problems.md](rtl/problems.md) for the RTL's known gaps.

Key architectural facts:
- **Data/Address width**: 16-bit **word-addressed** memory bus — addresses index 16-bit words, not bytes.
- **Register File**: 8 general-purpose registers (`r0` through `r7`). `r0` is hardwired to zero (writes are discarded), `r6` is the link register by convention (`jal #simm11` writes it), `r7` is the stack pointer (used by push/pop).
- **Special Registers**: `pc` (program counter, special reg 0) and `cr` (condition/control register, special reg 3), reachable only through the `110is` b-mode escape. Slots 1, 2, 4-7 are free.
- **Flags**: NZCV (Negative, Zero, Carry, Overflow) condition flags in `cr[15:12]`; the low bits of `cr` are reserved for control state.
- **I/O**: UART at word address `0xF000`: a write sends bits 7:0; a read returns bit 15 = a received byte was waiting and bits 7:0 = that byte, and removes it. `0xF001` reads status: bit 0 = room to send, bit 1 = a received byte waits. The emulator and the Nexys top implement this; the DE2-115 top wires Altera's RS232 IP differently.

## 2. Authoritative Documents

- [isa.txt](isa.txt): The authoritative Instruction Set Architecture specification, detailed opcode bits, addressing modes, and pseudoinstructions. The RTL and emulators are implementations of it.
- [rtl/problems.md](rtl/problems.md): Status of the RTL relative to `isa.txt` — which ISA revision it implements, how to build programs for it, and any known deviations. **Check this file before "fixing" a mismatch between implementations.**
- [isa-critique.md](isa-critique.md): Design-level review of the ISA, including stack pointer addressing limitations, opcode table layout, and expansion capabilities.

## 3. Codebase Directory Map

### Verilog RTL (CPU & Testbench)
- [rtl/cpu.v](rtl/cpu.v): Main CPU core pipeline implementation (Fetch and Execute stages).
- [rtl/alu.v](rtl/alu.v): Arithmetic Logic Unit (adds, subtracts, logical operations, rotates/shifts).
- [rtl/regfile.v](rtl/regfile.v): General purpose and special register files.
- [rtl/memory.v](rtl/memory.v): RAM for the testbench and the FPGA tops; Quartus and Vivado each need their own byte-lane coding to infer block RAM, chosen by `ALTERA_RESERVED_QIS`.
- [rtl/de2-115/top.v](rtl/de2-115/top.v): DE2-115 top: RAM below `0xF000`, UART at `0xF000`.
- [rtl/nexsys-a7/nexsys-a7.srcs/sources_1/new/top.sv](rtl/nexsys-a7/nexsys-a7.srcs/sources_1/new/top.sv): Nexys A7 top: cpu at 50 MHz from an MMCM, 32K words of RAM (aliased up to `0xEFFF`), `sw[0]` slow-steps the cpu, bus on the 7 segment display, the UART on the USB-UART at 115200 8N1.
- [rtl/uart_tx.v](rtl/uart_tx.v) & [rtl/uart_rx.v](rtl/uart_rx.v): 8N1 transmitter and receiver, each with a 16-byte FIFO, used by the Nexys top.
- [rtl/sim.v](rtl/sim.v) & [rtl/dpi_memory.v](rtl/dpi_memory.v): Simulation-specific Verilog wrappers.

### Rust Assembler
- [asm/src/main.rs](asm/src/main.rs): Entrypoint of the assembler. Invokes the `cpp` preprocessor first.
- [asm/src/parser.rs](asm/src/parser.rs): Syntax parsing implementation using Chumsky.
- [asm/src/codegen.rs](asm/src/codegen.rs): Binary and hex file generation passes (fixup/label resolution).
- [asm/src/isa.rs](asm/src/isa.rs): Mapping from instructions to binary encoding definitions.

### Rust Emulator
- [emu/src/main.rs](emu/src/main.rs): Entrypoint for loading `.bin` files and running the emulator.
- [emu/src/cpu.rs](emu/src/cpu.rs): CPU execution engine modeling the 2-stage pipeline behavior.
- [emu/src/decode.rs](emu/src/decode.rs): 16-bit ISA instruction parsing.
- [emu/src/bus.rs](emu/src/bus.rs): Memory map and I/O bus simulator. UART output goes to stdout; input comes from stdin, starting at the program's first read of `0xF000` (a terminal goes raw then and Ctrl-] quits); piped input ends the run once a data read finds it used up.

### Assembly Code Sources
- [src/test.asm](src/test.asm): Main unit test suite assembly program.
- [src/test-asm.asm](src/test-asm.asm): Assembler gold-vector test program (see `make test`).
- [src/isatest.asm](src/isatest.asm): Differential emulator-vs-RTL test; stores every instruction class's results from word 0x800 (see `make -C rtl check`).
- [src/clearmem.asm](src/clearmem.asm): Memory-clearing utility program.
- [src/uart.asm](src/uart.asm): Prints "hello" forever on the UART.
- [src/monitor.asm](src/monitor.asm): Serial monitor (dump, modify, go, help) with a command table and one-word vectors for putc/getc/puts; its header has the memory layout and calling convention.

### Hardwiring / FPGA programmer
- [arduino/TwoStage_ESP/TwoStage_ESP.ino](arduino/TwoStage_ESP/TwoStage_ESP.ino): ESP32/ESP8266 interface sketch used for loading binary code and interacting with the FPGA board.

## 4. Build & Test Commands

The top-level `makefile` orchestrates everything (`src` and `rtl` depend on `asm`):

```bash
make             # build assembler (release), assemble src/, verilate RTL, build emulator
make test        # assembler gold-vector test: assembles src/test-asm.asm, diffs against *.gold
make update-gold # regenerate src/test-asm.{hex,hex2,bin}.gold after intentional encoding changes
make clean
```

Component builds: `make -C asm`, `make -C src`, `make -C rtl`, `make -C emu` (asm/emu are `cargo build --release` underneath).

Rust unit tests (decoder and CPU-execution tests live in `emu/src/decode.rs` and `emu/src/cpu.rs`; assembler layout tests, such as jump and call relaxation, in `asm/src/codegen.rs`):

```bash
cd emu && cargo test
cd emu && cargo test decode::tests::some_test_name   # single test
cd asm && cargo test
```

RTL simulation (requires Verilator; GTKWave for waveforms):

```bash
make -C rtl        # build testbench + simulator
make -C rtl alu-test  # verilate alu.v alone and check it against a C++ reference model
make -C rtl check     # run src/isatest.asm and src/test.asm on emulator and RTL, compare RAM images
make -C rtl nexsys-uart-test     # run src/uart.asm on the Nexys top, decode its UART pin, compare with the emulator
make -C rtl nexsys-monitor-test  # type rtl/monitor_session.txt at src/monitor.asm on emulator and Nexys top, compare transcripts
rtl/build/nexsys-uart/Vtop -s -n 4  # uart.asm with sw[0] slow-stepping (~35 s); a held store must not resend
make -C rtl sim    # run Vsim with src/test.hex loaded
make -C rtl vcd    # run testbench, dump rtl/build/trace.vcd
make -C rtl wave   # open trace in gtkwave (needs X11)
```

FPGA builds load a program into RAM at synthesis (`$readmemh`), so run `make -C src` first; a missing hex is only a warning and gives an empty RAM. The DE2-115 always loads `src/test.hex`; the Nexys top loads `src/test.hex` unless `build.tcl` is given another program.

```bash
cd rtl/de2-115 && quartus_sh --flow compile 2stage -c top
cd rtl/nexsys-a7 && vivado -mode batch -nojournal -nolog -source build.tcl -tclargs monitor < /dev/null  # src/monitor.hex; no arg = test
cd rtl/nexsys-a7 && vivado -mode batch -nojournal -nolog -source program.tcl < /dev/null             # JTAG load of the last build
```

The Nexys A7's UART is the second port of its FT2232: `screen /dev/serial/by-id/usb-Digilent_*-if01-port0 115200`.

Run the emulator:

```bash
emu/target/release/emu src/test.bin
emu/target/release/emu --trace-inst --trace-regs --trace-mem --load-addr 0x0100 <file.bin>
emu/target/release/emu --dump-mem ram.bin <file.bin>   # write final RAM (0xF000 words, native endian) on halt
```

## 5. Assembler Pipeline

`asm` pipes input through the standard `cpp` preprocessor (so `.asm` files may use `#define`/`#include`), parses with Chumsky ([asm/src/parser.rs](asm/src/parser.rs)), and does layout and label/fixup resolution in [asm/src/codegen.rs](asm/src/codegen.rs). Layout repeats until stable: `call`, `jmp` and pc-relative `ldr`/`str` to a label start one word and lengthen only if they can't reach, while `b`, `b<cond>` and `jal label` are always one word and out of reach is an error. Numbers are decimal, `0x` hex, or a character literal (`'a'`, `'\r'`, `'\x7f'`; escapes `\n \r \t \b \0 \\ \' \" \xHH`), which is its ASCII value. Strings are double-quoted only and take the same escapes; other text in them is UTF-8. `.word` takes a comma-separated list. Instruction encodings live in [asm/src/isa.rs](asm/src/isa.rs); the emulator's decoder is [emu/src/decode.rs](emu/src/decode.rs) — a change to one usually requires a matching change in the other, plus [rtl/cpu.v](rtl/cpu.v)/[rtl/alu.v](rtl/alu.v), and re-running `make test` (and `make update-gold` if the new encoding is intentional).

Memory operands take either the isa.txt bracket form or plain comma operands: `ldr r1, [r2 + 4]` is `ldr r1, r2, 4`, and `[a - expr]`, `[a]` and `[expr]` also work. Brackets are rejected on non-memory instructions.

Output formats: `-o` raw binary, `-x` hex, `-X` "hex2" alternate format. `src/makefile` builds all three for every `.asm` file.

## 6. Commit Message Style Guide

When committing changes to this repository, prefix the commit message with a bracketed topic matching the modified component(s), for example:
- `[isa]` for ISA design/documentation changes
- `[asm]` for Rust assembler changes
- `[rtl]` for Verilog pipeline changes
- `[emu]` for Rust emulator changes
- `[arduino]` for FPGA/Arduino code changes
- `[docs]` or `[AGENT]` for agent guide/documentation changes

Multiple prefixes can be combined if a change spans multiple components, e.g., `[isa][asm] message`.
