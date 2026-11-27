# 2stage Emulator

This is a fast, command-line cycle-accurate emulator for the 2stage 16-bit CPU architecture written in Rust.

It emulates the core execution pipeline including memory accesses, the 8 general purpose registers, special registers (`pc`, `lr`, `sp`, `cr`), NZCV status flags, and the I/O bus including a simple UART at `0xF000` (data) and `0xF001` (status).

UART output goes to stdout. Input comes from stdin, starting at the program's first read of the data register; until then status bit 1 reads 0. A terminal is switched to raw mode then (no echo, no line buffering; it is restored on exit) and Ctrl-] quits. A data read with nothing waiting blocks up to 1 ms, so a program spinning on input doesn't spin the host. Piped input ends the run once the program reads the data register after the input is used up, so a scripted session terminates:
```bash
./target/release/emu ../src/monitor.bin                          # interactive
printf 'd 0 8\n' | ./target/release/emu ../src/monitor.bin       # scripted
```

## Requirements
- Rust (Cargo)

## Building
You can build the emulator directly using Cargo:
```bash
cargo build --release
```
Or you can use the top-level project `Makefile`:
```bash
make emu
# or
make
```

## Running
You can run any compiled `.bin` file directly through Cargo:
```bash
cargo run --release -- ../src/uart.bin
```
Or you can use the built binary:
```bash
./target/release/emu ../src/uart.bin
```

### Options
You can configure the load address and enable various traces:
```bash
# Load binary at word address 0x0100 instead of 0x0000
./target/release/emu --load-addr 0x0100 ../src/uart.bin

# Trace all instruction executions (prints PC, instruction hex, and decoded assembly)
./target/release/emu --trace-inst ../src/test.bin

# Trace all memory bus reads and writes
./target/release/emu --trace-mem ../src/test.bin
```

## Testing
Unit tests validating both the bitwise instruction decoder and CPU execution behaviors (e.g. status flags, overflow) are included.
```bash
cargo test
```
