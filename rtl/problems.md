# Known Issues / Problems

## 0. Status

`rtl/cpu.v` implements `isa.txt` as revised in September 2026 (sp = r7, jal, the
`110LM`/`1110L` memory quadrant with byte enables on the bus, `P0C rrrrrrrr` push/pop,
crset/crclr, the `10000`/`110is` b modes). `make -C rtl check` assembles `src/isatest.asm`
and `src/test.asm`, runs each on the emulator and on `Vsim`, and compares the final RAM
images word for word; keep it passing. `make -C rtl alu-test` checks the ALU alone.

Known gaps relative to the emulator:

- Reserved encodings (b mode `111xx`, opcodes `11110`/`11111`, `10 1111 1`, special
  registers 1/2/4-7, special d outside addnw, pc as d) execute as nops; the emulator
  halts on them.
- There is no halt: a branch to self spins, so `Vsim` runs to its cycle limit.
- pop takes two bus cycles per register (address, then data); push takes one.
- `de2-115/top.v` predates the `be` (byte enable) output on the cpu and the `be` input
  on `memory`; it needs rewiring before the FPGA build is attempted.

## ALU and flags

`rtl/alu.v` follows the ARM-style flag semantics in `isa.txt` (sub/sbc carry means
no borrow, shifts write C from the last bit shifted out, `ror` is logical) and the
branch conditions in `cpu.v` match the conditions table. `make -C rtl alu-test`
checks `alu.v` against a C++ reference model over every op; keep it passing when
touching the ALU.
