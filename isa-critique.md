# ISA Critique

A design-level review of the 2stage 16-bit ISA. RTL implementation bugs are tracked
separately in `rtl/problems.md`; this document focuses on the ISA specification itself.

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

Because `sp` (Special Reg 2) is not in the main register file, any ALU or Load/Store operation that uses `sp` as the base register (the `a` operand) must use the `11ida` encoding in the `b` field to toggle the special register bank (`a=1`). Because the `b` field is entirely consumed by the `11ida` escape code, the actual offset applied must be either `0` (if `i=0`) or the next 16-bit word (if `i=1`).

Consequently, the ISA completely loses the ability to use the 4-bit immediate offset when dealing with the stack pointer. `ldr r1, [sp]` is a single word, but every stack-relative access with a non-zero offset (like `ldr r1, [sp + #4]`) is forced to be a 32-bit instruction. Note that this is not limited to load/store: `add r1, sp, #4` (address-of-local) and `sub sp, sp, #4` (frame allocation) pay the same 2-word tax, since the escape applies to all ALU ops.

**Proposed Solutions** (ranked; 1 is the interim answer, 2 and 4 are the real ISA candidates):

1. **Software mitigation (Frame Pointer):** Standardize `r7` as a Frame Pointer (`fp`): `mov r7, sp` in the function prologue is a single word (`addnw r7, sp, #0` via the `a`-special toggle with `i=0`). All local accesses then use `ldr r1, [r7 + #4]`, which takes advantage of the native 4-bit offset since `r7` is a standard register. This is opt-in per function — leaf functions and hand-tuned asm keep all 7 GPRs — and requires zero ISA changes, so it is the right answer while the ISA is still fluid, and it composes with any of the options below.

2. **ISA mitigation 1 (Swap SP with R7):** Make the stack pointer one of the 8 main registers in hardware (`r7 = sp`). This is the classic answer (PDP-11, MSP430, ARM all keep sp in the main file) and fixes everything uniformly — `[sp ± imm4]`, `[sp + reg]`, sp arithmetic, address-of-local — with zero new encodings. It actually *frees* encoding space: the `S` bit in push/pop's `PLSC` becomes redundant (r7's bit already exists in the reglist), and special reg slot 2 opens up for a future banked/interrupt sp. Cost: a permanent 6-GPR pool — though in any non-leaf compiled function option 1 costs r7 anyway, so the effective difference is felt mainly in leaf functions and hand-written asm.

3. **ISA mitigation 2 (Dedicated `ldr.sp`/`str.sp`):** Use 2 of the 8 slots in the unused `11xxx` opcode space for dedicated stack load/store instructions (e.g., `11000 DDD oooooooo`), giving an 8-bit unsigned offset (0-255 words) while preserving all 7 GPRs. **On reflection this is the weakest option**: it spends a quarter of the remaining top-level opcode space (space wanted for `ldrb`/`strb`, multiply) to fix only the load/store half of the problem — sp arithmetic stays 2-word; the 8-bit offset is far beyond realistic frame sizes on this machine, a sign the encoding spends bits in the wrong place; and the motivating "compiled code density" concern is speculative until a compiler exists.

4. **ISA mitigation 3 (Reinterpret `a=r0` in ldr/str as sp):** For loads and stores, the `a = r0` encodings are nearly dead space: `[r0 + rB]` is fully redundant with `[rB + #0]`, and `[r0 + imm4]` is a marginal 16-word absolute window at 0xFFF8-0x0007. Redefine, *for ldr/str only, in the non-escape `b` modes*, `a`-field = 000 to mean **sp**. This yields one-word `ldr/str d, [sp + #imm4]` *and* `ldr/str d, [sp + rB]` (which no other option provides — useful for arrays on the stack), keeps all 7 GPRs, and consumes zero opcode space. Keeping the `11ida` escape's `a=000` as true r0 preserves the useful 2-word absolute form `ldr d, [#addr16]`. Costs: a decode special case (`op` is ldr/str, `a==000`, `b` not escape), and sp arithmetic remains 2-word — pair with the fp convention or accept 2-word frame setup in prologues.

**Recommendation:** adopt option 1 now (it's free). When ready to commit an ISA change, the real choice is 2 vs. 4: pick 2 for a uniform, classic design at the cost of a 6-GPR pool; pick 4 to keep 7 GPRs at the cost of a decode irregularity and 2-word frame setup. Drop option 3.

---

## Minor / Cosmetic

- The `11xxx` opcode space (8 slots, 25% of the table) is completely unused. Not a
  bug, but worth noting as the primary expansion space for future additions (byte
  memory access, multiply, etc.).
- `isa.txt` already observes (in the long-branch section) that the `L=0` long
  branches are synthesizable via `addnw pc, ...`; taking that suggestion would free
  the `10 1111 0...` encodings as additional expansion space.
- The escape combination `11ida = 11000` (i=0, d=0, a=0) is redundant with immediate
  `#0` — one spare `b`-field encoding if a flag is ever needed.
- Shift immediates being unsigned 4-bit means `ror #8` (byte swap) is a single word —
  a nice property worth preserving through any encoding changes.
- No byte-level `ldrb`/`strb`. All memory operations are 16-bit word-sized. This
  makes string operations and byte-oriented I/O awkward.
- No interrupt/exception mechanism is described at the ISA level, making the CPU
  unsuitable for any OS or interrupt-driven use without out-of-band additions.
