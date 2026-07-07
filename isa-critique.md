# ISA Critique

A design-level review of the 2stage 16-bit ISA. RTL implementation bugs are tracked
separately in `problems.md`; this document focuses on the ISA specification itself.

---

## Design Discussion

### r0 = zero: worth it?

**The addressing-mode argument is weak.** The `b` field already has a 4-bit signed
immediate mode (`0XXXX`) that covers `a + 0` directly without needing r0. So r0=zero
doesn't simplify addressing much in practice.

**The real value is opcode-free flag operations.** Without r0 as a discard sink,
`cmp`, `tst`, `teq`, and `cmn` each need their own opcode. Combined with a dedicated
`mov` and `neg`, that's 5–6 opcode slots consumed to replace what r0=zero provides
for free. In a 32-entry opcode table that is already half spoken for, that is
expensive.

**The cost is real but bounded.** You're down to 7 usable GPRs (r1–r7). With lr and
sp accessible only via the special `11ida` encoding, register pressure in moderately
complex functions will be felt. For a hobby/educational 16-bit CPU this is acceptable;
for a compiler target it would be tight.

**Conclusion:** r0=zero is the right call for this design. The opcode savings outweigh
the lost register, especially given the tight 16-bit encoding budget.

### `mov` (no CC writeback) vs. using `add`/`or`

The current `mov` (opcode `00000`) is defined as `d = a + b` with no CC update. The
question is whether this is worth an opcode slot versus just using `or d, a, #0` or
`add d, a, #0`.

**The no-CC-writeback property is genuinely valuable.** The critical pattern:

```asm
cmp  r1, r2
mov  r3, r4    ; must not clobber CC before the branch
beq  somewhere
```

Neither `add` nor `or` substitutes here because both update flags. Without a CC-free
copy, code must be restructured or the CC register saved/restored around every such
move, which is expensive on a machine with no dedicated CC-save instruction.

**The "special case" cost is minimal.** CC-writeback behavior is already a per-opcode
property in the decode table (NZCV / NZ / none). Adding one more entry in that table
for `mov` is essentially free.

**The name is slightly misleading.** `mov` is really a *silent add* — `d = a + b`
with no flag side effects. It works as a register copy (`mov d, a` → `a + r0`) but
also for silent address arithmetic with two operands.

**The deeper alternative would be an S-bit** (à la ARM) on every instruction to
optionally suppress CC writeback. This is elegant but costs 1 bit from somewhere in
an already tight 16-bit encoding, so it is probably not worth it here.

**Conclusion:** Keep `mov` (now appropriately renamed to `addnw` for clarity).

### Severe instruction bloat for stack-relative addressing

Because `sp` (Special Reg 1) is not in the main register file, any ALU or Load/Store operation that uses `sp` as the base register (the `a` operand) must use the `11ida` encoding in the `b` field to toggle the special register bank (`a=1`). Because the `b` field is entirely consumed by the `11ida` escape code, the actual offset applied must be either `0` (if `i=0`) or the next 16-bit word (if `i=1`).

Consequently, the ISA completely loses the ability to use the 4-bit immediate offset when dealing with the stack pointer. Every stack-relative memory access with a non-zero offset (like `ldr r1, [sp + #4]`) is forced to be a 32-bit instruction. This will cause massive code size bloat in compiled code where stack spills and local variables are heavily utilized.

**Proposed Solutions:**

1. **Software mitigation (Frame Pointer):** By standardizing `r7` as a Frame Pointer (`fp`), we can do `mov r7, sp` in the function prologue. All local accesses then use `ldr r1, [r7 + #4]`, which takes advantage of the native 4-bit offset since `r7` is a standard register. This reduces the GPR pool to 6 but requires zero ISA changes.
2. **ISA mitigation 1 (Swap SP with R7):** Make the stack pointer one of the 8 main registers in hardware (e.g. `r7 = sp`). This inherently fixes the load/store problem at the cost of a permanent GPR slot.
3. **ISA mitigation 2 (Dedicated `ldr.sp`/`str.sp`):** Utilize 2 of the 8 available slots in the entirely unused `11xxx` opcode space to introduce dedicated stack load/store instructions (e.g., `11000 DDD oooooooo`). This approach is highly recommended as it preserves all 7 GPRs and grants a massive 8-bit unsigned offset (0-255 words) for local frames, vastly improving compiled code density.

---

## Minor / Cosmetic

- The `11xxx` opcode space (8 slots, 25% of the table) is completely unused. Not a
  bug, but worth noting as the primary expansion space for future additions (byte
  memory access, multiply, etc.).
- No byte-level `ldrb`/`strb`. All memory operations are 16-bit word-sized. This
  makes string operations and byte-oriented I/O awkward.
- No interrupt/exception mechanism is described at the ISA level, making the CPU
  unsuitable for any OS or interrupt-driven use without out-of-band additions.
