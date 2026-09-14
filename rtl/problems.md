# Known Issues / Problems

## 0. The RTL implements the pre-revision ISA

`rtl/cpu.v` decodes the ISA as it stood before the September 2026 revision recorded in
`isa-critique.md` (bl and the `10 1111` long-branch block, lr/sp as special registers,
ldr/str at `01100`/`01101`, the `11ida` b-field escape) and has no push/pop. Programs
assembled by the current `asm/` do not run on it; to exercise the RTL as-is, build the
assembler from a commit before `bd50a41` (`git archive 9c291f1 asm src`) and assemble
that revision's `src/*.asm`. The Verilator harness itself (`make -C rtl`, `make -C rtl
vcd`, `build/Vsim -im <hex> -om <bin>`) is current and works with such programs.

## ALU and flags

`rtl/alu.v` follows the ARM-style flag semantics in `isa.txt` (sub/sbc carry means
no borrow, shifts write C from the last bit shifted out, `ror` is logical) and the
branch conditions in `cpu.v` match the conditions table. `make -C rtl alu-test`
checks `alu.v` against a C++ reference model over every op; keep it passing when
touching the ALU.
