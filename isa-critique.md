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

**Recommendation:** adopt option 1 now (it's free). The memory-quadrant proposal below
supersedes this ranking for the load/store half of the problem: its `[sp + #imm7]` form
is option 3 done properly (part of a coherent format family, paid for by the space `jal`
refunds) and it obsoletes option 4 entirely. What remains for the options above is sp
*arithmetic* — option 2 (sp = r7) is still the only thing that makes `sub sp, sp, #n`
one word, so it reduces to a question of frame-setup density vs. a 6-GPR pool.

### Synthesizing branches: `jal` and retiring the long-branch block

`isa.txt` already notes that the `L=0` long branches are synthesizable via `addnw` to
pc. The linking form is synthesizable too, because reading `pc` as an operand yields
the address of the *next* instruction:

```asm
addnw r6, pc, #1     ; 2 words (escape i=1): r6 = A+2 + 1 = A+3 = return address
addnw pc, rX, #0     ; 1 word  (escape d-special): the branch
```

Three words versus `bl rX`'s one — and the overhead is the `11ida` escape tax again,
the same disease as the sp problem. So the L bit buys density, not fundamental
capability. That raises the question: can a single instruction replace it and free the
entire `10 1111` block?

**Proposal: `jal d, a, b`** (no CC writeback): `d ← next_pc; pc ← a + b`. A
swap-with-pc instruction is the `d == a, b == 0` special case of this; keeping `d`
separate means the target register survives the call (calling a function pointer in a
loop), and the `b` field gives computed targets (`jal r6, rX, rY` for call tables)
that `bl` cannot express. Density matches `bl` everywhere:

- `jal r6, rX, #0` — 1 word (reg target, same as `bl rX`)
- `jal r6, r0, #imm16` — 2 words, absolute (same as `bl #imm`)
- `jal r6, pc, #imm16` — 2 words, pc-relative (same as `bl #imm`)
- `ret` stays `addnw pc, lr, #0` — 1 word

**Optional second form: `jal #simm11`** — a one-word pc-relative call with ±1024-word
reach and the link register implied by ABI convention (the RISC-V `jal` / ARM `bl`
shape). This *beats* the current 2-word `bl #imm16` for most intra-program calls; the
general form covers the rest. It can be added independently later.

**Hardware cost is essentially zero.** The regfile is a 1-write-port GPR array with
pc/lr/sp/cr as individual flops outside it; `bl` already writes lr and redirects pc in
the same instruction, so `jal` merely steers that write to the GPR port. The emulator
change is a few lines.

**The cascade:** with `jal` in place (plus `addnw`-to-pc for plain jumps), the entire
`10 1111` long-branch block and the L-bit mechanism retire. Further, with the link
destination being any GPR, `lr` need not be an architectural register at all — it
becomes an ABI convention (the MIPS/RISC-V `ra` model), freeing special reg slot 1 and
dissolving the push/pop `L` bit (the link GPR is pushed via its ordinary reglist bit).
The tension: conventions eat a small register file quickly. r0 = zero, sp = r7, lr = r6
leaves 5 free GPRs — exactly PDP-11 territory (r0–r5, sp, pc), so there is precedent,
but it interacts directly with the stack-option choice above.

### A memory quadrant: moving `ldr`/`str` into `11xxx`

Moving `ldr`/`str` out of `01100`/`01101` into `11xxx` is, by itself, slot-neutral:
all 24 non-branch top-level slots carry the same 11 payload bits, so relocation frees
two slots here and consumes two there. The value is that relocation is the excuse to
**redesign the load/store encoding**: today `ldr`/`str` inherit the ALU format by
accident of history, and the ALU format (specifically the `11ida` escape) is exactly
what is wrong with them. A purpose-built memory family in the quadrant:

```
11 L B M  <11 payload bits>        top bits 15:14 = 11 → memory op
   │ │ └── mode: 0 = general, 1 = special-base
   │ └──── size: 0 = word, 1 = byte
   └────── 0 = load, 1 = store

M=0:  DDD AAA bbbbb     general [rA + b], the exact current format and b-modes
M=1:  DDD S ooooooo     [sp + #imm7] or [pc + #imm7]  (S selects the base)
```

What this lands, all at once:

- **One-word `ldr/str d, [sp + 0..127]`** — the stack load/store problem solved with
  more reach than any imm4-based option and no decode irregularity.
- **One-word `ldr d, [pc + #imm7]`** — pc-relative literal pools, currently impossible
  in under 2 words, and something none of the stack options attempted.
- **`ldrb`/`strb`** in the B bit — though the semantics of byte addresses on a
  word-addressed bus is its own open design question.
- **Clean hardware decode**: `is_mem = op[15:14] == 2'b11`, then L/B/M are field bits,
  versus scattered opcode compares.

The freed `01100`/`01101` slots are the natural home for the `jal` pair — the general
form sits adjacent to the ALU ops whose format and b-mode decoder it shares. The
combined ledger: spend the `11xxx` quadrant on memory; get back the two old ldr/str
slots (→ `jal`), the entire `10 1111` block, the L-bit mechanism, and optionally lr's
special-reg slot. Still unsolved: sp arithmetic (`sub sp, sp, #n`) remains 2-word
(see option 2 above), and the full quadrant leaves no room for multiply — though the
byte forms can be deferred (drop the B bit, use only `110xx`, keep `111xx` free),
since the M=1 forms are the part earning its keep today.

A lower-churn alternative exists — leave word `ldr`/`str` where they are and add only
the new forms (sp/pc-offset, byte) to `11xxx` — but while the ISA is fluid and the
emulator is the only implementation tracking it, churn is as cheap as it will ever
be, and the orthogonal-quadrant decode is a lasting win. **Recommended: do the move.**

---

## Minor / Cosmetic

- The `11xxx` opcode space (8 slots, 25% of the table) is completely unused — the
  primary expansion space. The memory-quadrant proposal above is one way to lay it
  out; if that is not taken, byte access and multiply are the leading claimants.
- The escape combination `11ida = 11000` (i=0, d=0, a=0) is redundant with immediate
  `#0` — one spare `b`-field encoding if a flag is ever needed.
- Shift immediates being unsigned 4-bit means `ror #8` (byte swap) is a single word —
  a nice property worth preserving through any encoding changes.
- No byte-level `ldrb`/`strb`. All memory operations are 16-bit word-sized, which
  makes string operations and byte-oriented I/O awkward. The memory-quadrant B bit
  provides encoding room, but the byte-address semantics on a word-addressed bus
  remain an open design question.
- No interrupt/exception mechanism is described at the ISA level, making the CPU
  unsuitable for any OS or interrupt-driven use without out-of-band additions.
