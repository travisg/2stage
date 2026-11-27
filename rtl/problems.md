# Known Issues / Problems

## 0. Status

`rtl/cpu.v` implements `isa.txt` as revised in September 2026 (sp = r7, jal, the
`110LM`/`1110L` memory quadrant with byte enables on the bus, `P0C rrrrrrrr` push/pop,
crset/crclr, the `10000`/`110is` b modes). `make -C rtl check` assembles `src/isatest.asm`
and `src/test.asm`, runs each on the emulator and on `Vsim`, and compares the final RAM
images word for word; keep it passing. `make -C rtl alu-test` checks the ALU alone.

Known gaps relative to the emulator:

- The emulator halts on reserved encodings; the RTL does not trap them. Some are nops,
  the rest decode their reserved fields as don't-care:
  - nops: opcodes `11110`/`11111`, `10 1111 1`, jal with special d, and any alu op with
    special d other than `addnw cr` (flags are left alone too).
  - b mode `111xx` runs the op with b = 0.
  - special registers 1/2/4-7 as a read as 0.
  - load/store with special d uses the general register in the D field.
  - push/pop ignore bit 9.
- There is no halt: a branch to self spins, so `Vsim` runs to its cycle limit.
- pop takes two bus cycles per register (address, then data); push takes one.

## Bus

`re` is high on every cycle the fetcher runs, including store cycles, so a store
puts `re` and `we` up together. A device with a read side effect (the Nexys top's
receive FIFO, popped by a read of `0xF000`) must qualify its read with `!we`.

## ALU and flags

`rtl/alu.v` follows the ARM-style flag semantics in `isa.txt` (sub/sbc carry means
no borrow, shifts write C from the last bit shifted out, `ror` is logical) and the
branch conditions in `cpu.v` match the conditions table. `make -C rtl alu-test`
checks `alu.v` against a C++ reference model over every op; keep it passing when
touching the ALU.
