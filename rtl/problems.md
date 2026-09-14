# Known Issues / Problems

## 0. The RTL implements the pre-revision ISA

`rtl/cpu.v` decodes the ISA as it stood before the September 2026 revision recorded in
`isa-critique.md` (bl and the `10 1111` long-branch block, lr/sp as special registers,
ldr/str at `01100`/`01101`, the `11ida` b-field escape) and has no push/pop. Programs
assembled by the current `asm/` do not run on it; to exercise the RTL as-is, build the
assembler from a commit before `bd50a41` (`git archive 9c291f1 asm src`) and assemble
that revision's `src/*.asm`. The Verilator harness itself (`make -C rtl`, `make -C rtl
vcd`, `build/Vsim -im <hex> -om <bin>`) is current and works with such programs.

## 1. `add` incorrectly includes carry in ALU (alu.v)

In `rtl/alu.v`, both `add` (opcode `0001`) and `adc` (opcode `0010`) use `a + b + carry_in`. The ISA defines `add` as `a + b` with no carry. Only `adc` should include carry.

```verilog
/* add */ 4'b0001: result = a + b + carry_in;  // BUG: should be a + b
/* adc */ 4'b0010: result = a + b + carry_in;  // correct
```

## 2. `hi` / `ls` branch conditions use V flag instead of C flag (cpu.v)

In `rtl/cpu.v`, the unsigned comparison conditions `hi` and `ls` test `reg_cc_v` (overflow) but the ISA defines them in terms of the carry flag `C`. All unsigned comparisons that rely on `hi`/`ls` will silently produce wrong results.

```verilog
/* hi */ 4'b1000: s2_to_s1_take_branch = reg_cc_v && !reg_cc_z;  // BUG: should be reg_cc_c
/* ls */ 4'b1001: s2_to_s1_take_branch = !reg_cc_v || reg_cc_z;  // BUG: should be !reg_cc_c
```

## 3. `ror` uses arithmetic right shift instead of logical (alu.v)

In `rtl/alu.v`, the ROR implementation uses `$signed(a) >>> b` (arithmetic, sign-extending) for the right-shift portion. It should use `a >> b` (logical). When the MSB of `a` is set the upper bits get incorrectly filled with 1s before being ORed with the left-shift portion.

```verilog
// BUG:
result = ($signed(a) >>> b) | (a << (WIDTH-b));
// Should be:
result = (a >> b) | (a << (WIDTH-b));
```

## 4. Carry flag computation is wrong for subtraction (alu.v)

The carry flag (`cc_out[1]`) is computed using a sign-bit heuristic that is only valid for addition:

```verilog
cc_out[1] = (a_neg & b_neg) || ((a_neg ^ b_neg) && !result_neg);
```

For subtraction the carry (borrow) should reflect whether an unsigned underflow occurred, i.e. `unsigned a >= unsigned b`. The current formula gives wrong carry results for many subtraction operand combinations, which breaks subsequent `cs`/`cc`/`hi`/`ls` conditional branches after a `sub`/`sbc`/`cmp`.

Example failure: `a=0x8001, b=0x0001` → result=`0x8000`. Formula yields C=0, but correct ARM-style C=1 (no borrow since `0x8001 >= 0x0001` unsigned).

## 5. `sbc` carry polarity is inverted relative to ARM convention in RTL (alu.v)

The ISA documents ARM-style conditions, and the Arduino emulator implements this correctly (using `C=1` for no-borrow, `C=0` for borrow). However, the Verilog ALU (`rtl/alu.v`) defines `sbc` as `a - b - carry`. In ARM, `sbc` is `a - b - (1 - C)` = `a - b + C - 1`. This means the carry polarity for multi-word subtraction in the RTL is the opposite of ARM:

| C flag | ARM / Emulator `sbc` result | Verilog RTL `sbc` result |
|--------|-----------------------------|--------------------------|
| C=1 (no borrow) | `a - b` | `a - b - 1` |
| C=0 (borrow)    | `a - b - 1` | `a - b` |

Code that chains `sub`/`sbc` pairs for 32-bit arithmetic expecting ARM semantics will produce wrong results when running on the RTL simulator.
