# ISA Critique

A design-level review of the 2stage 16-bit ISA. RTL implementation bugs are tracked
separately in `rtl/problems.md`; this document focuses on the ISA specification itself.

---

## Decisions

The proposals in the Design Discussion below have been decided; that section is kept
as the rationale. What was decided, and the ISA that results:

1. **sp = r7.** The stack pointer lives in the register file. Special reg slot 2 and
   the push/pop `S` bit are freed. Frame allocation, address-of-local and `[sp + imm4]`
   are all one word with no special handling.
2. **`jal` replaces the long-branch block.** `jal d, a, b` (`d ← next_pc; pc ← a + b`,
   no CC) takes `01100`; one-word `jal #simm11` takes `01101`. The `10 1111` block and
   the L bit retire. **lr is a convention: r6.** `jal #simm11` links to r6 in hardware
   (the RISC-V `c.jal` shape). Special reg slot 1 and the push/pop `L` bit are freed.
   `jal` with `d = r0` is the plain computed jump, so pc is never written through the
   escape: `ret` is `jal r0, r6, #0`, `jmp rX` is `jal r0, rX, #0`.
3. **Memory quadrant, byte forms in the general form only.** `ldr`/`str` move to
   `110LM`; `ldrb`/`strb` take `1110L`; `1111x` is held for mul/div.
4. **Byte addresses are true byte addresses.** For `ldrb`/`strb`, `ea = rA + b` is a
   16-bit byte address: word `ea >> 1`, byte `ea & 1`, even address = low byte. A
   register holds a real byte pointer; word↔byte pointer conversion is a shift. Byte
   reach is the low 32K words. `ldrb` zero-extends; `strb` writes the low 8 bits of
   `d` into the selected byte (byte enables or read-modify-write on the word bus).

Consequences that fall out:

- **b-field reclaim proceeds** (it was gated on 1 and 2), keeping the `i` bit on the
  special modes. **Position independence is a requirement**, so the pc-relative long
  forms stay: `jal r6, pc, #imm16` (far call) and `addnw rX, pc, #imm16` (`adr`) are
  2 words via a-special + imm16. Four b-modes free rather than six.
- **Register conventions:** r0 = zero, r6 = link, r7 = sp. Five free GPRs.
- **push/pop** becomes `P0C rrrrrrrr`: the freed `S` bit goes to r0 (push stores a
  zero word, pop discards one), making the reglist a uniform r7..r0 field; `C` moves
  to bit 8, bit 9 is free. r7 keeps the old sp rules (push stores the pre-push value,
  pop's loaded value wins at the end). Frame order is unchanged: r0 lowest, pc highest,
  pc loaded last.
- **Special regs:** only pc (0) and cr (3) remain; 1, 2, 4–7 free for interrupt state.

Resulting opcode map:

```
00000-01011  ALU ops (unchanged)
01100  jal d, a, b        d <- next_pc; pc <- a + b   (no CC; ALU format)
01101  jal #simm11        r6 <- pc+1; pc <- pc+1+simm11
01110  pop  {r0-r7, cr, pc}    P0C rrrrrrrr
01111  push {r0-r7, cr, pc}    P0C rrrrrrrr
10CCCC oooooooooo         b<cond> #simm10   (CCCC != 1111)
10 1111 0 s mmmmmmmm      crset/crclr #mask: cr[7:0] |= mask / &= ~mask
10 1111 1 xxxxxxxxx       free (512 encodings): reti/wfi/halt candidates
11000  ldr  d, [rA + b]           general form, ALU b-modes
11001  ldr  d, [sp|pc + #imm7]    DDD S ooooooo, S: 0 = sp, 1 = pc
11010  str  d, [rA + b]
11011  str  d, [sp|pc + #imm7]
11100  ldrb d, [rA + b]           byte address
11101  strb d, [rA + b]           byte address
11110  free (mul)
11111  free (div)
```

b-field after the reclaim:

```
0XXXX   imm4 (signed; unsigned for shifts)
10BBB   reg, BBB != 0
10000   imm16 in next word, normal regs
110is   special access: s=0 a-special (read), s=1 d-special (write)
                        i=0 b = 0, i=1 b = imm16 in next word
111xx   free
```

With sp in the regfile, the `[sp + #imm7]` form is reach (0–127 vs imm4's -8..7),
not a density fix; the `[pc + #imm7]` half is the literal-pool enabler.

---

## Design Discussion

(Settled questions — r0 = zero and the CC-free `addnw` — have been reviewed and kept;
their justifications were removed from this document once the decisions were final.)

### Severe instruction bloat for stack-relative addressing

**Decided: option 2 (sp = r7).** Rationale below.

Because `sp` (Special Reg 2) is not in the main register file, any ALU or Load/Store operation that uses `sp` as the base register (the `a` operand) must use the `11ida` encoding in the `b` field to toggle the special register bank (`a=1`). Because the `b` field is entirely consumed by the `11ida` escape code, the actual offset applied must be either `0` (if `i=0`) or the next 16-bit word (if `i=1`).

Consequently, the ISA completely loses the ability to use the 4-bit immediate offset when dealing with the stack pointer. `ldr r1, [sp]` is a single word, but every stack-relative access with a non-zero offset (like `ldr r1, [sp + #4]`) is forced to be a 32-bit instruction. Note that this is not limited to load/store: `add r1, sp, #4` (address-of-local) and `sub sp, sp, #4` (frame allocation) pay the same 2-word tax, since the escape applies to all ALU ops.

**Proposed Solutions** (ranked; 1 is the interim answer, 2 and 4 are the real ISA candidates):

1. **Software mitigation (Frame Pointer):** Standardize `r7` as a Frame Pointer (`fp`): `mov r7, sp` in the function prologue is a single word (`addnw r7, sp, #0` via the `a`-special toggle with `i=0`). All local accesses then use `ldr r1, [r7 + #4]`, which takes advantage of the native 4-bit offset since `r7` is a standard register. This is opt-in per function — leaf functions and hand-tuned asm keep all 7 GPRs — and requires zero ISA changes, so it is the right answer while the ISA is still fluid, and it composes with any of the options below.

2. **ISA mitigation 1 (Swap SP with R7):** Make the stack pointer one of the 8 main registers in hardware (`r7 = sp`). This is the classic answer (PDP-11, MSP430, ARM all keep sp in the main file) and fixes everything uniformly — `[sp ± imm4]`, `[sp + reg]`, sp arithmetic, address-of-local — with zero new encodings. It actually *frees* encoding space: the `S` bit in push/pop's `PLSC` becomes redundant (r7's bit already exists in the reglist), and special reg slot 2 opens up for a future banked/interrupt sp. Cost: a permanent 6-GPR pool — though in any non-leaf compiled function option 1 costs r7 anyway, so the effective difference is felt mainly in leaf functions and hand-written asm.

3. **ISA mitigation 2 (Dedicated `ldr.sp`/`str.sp`):** Use 2 of the 8 slots in the unused `11xxx` opcode space for dedicated stack load/store instructions (e.g., `11000 DDD oooooooo`), giving an 8-bit unsigned offset (0-255 words) while preserving all 7 GPRs. **On reflection this is the weakest option**: it spends a quarter of the remaining top-level opcode space (space wanted for `ldrb`/`strb`, multiply) to fix only the load/store half of the problem — sp arithmetic stays 2-word; the 8-bit offset is far beyond realistic frame sizes on this machine, a sign the encoding spends bits in the wrong place; and the motivating "compiled code density" concern is speculative until a compiler exists.

4. **ISA mitigation 3 (Reinterpret `a=r0` in ldr/str as sp):** For loads and stores, the `a = r0` encodings are nearly dead space: `[r0 + rB]` is fully redundant with `[rB + #0]`, and `[r0 + imm4]` is a marginal 16-word absolute window at 0xFFF8-0x0007. Redefine, *for ldr/str only, in the non-escape `b` modes*, `a`-field = 000 to mean **sp**. This yields one-word `ldr/str d, [sp + #imm4]` *and* `ldr/str d, [sp + rB]` (which no other option provides — useful for arrays on the stack), keeps all 7 GPRs, and consumes zero opcode space. Keeping the `11ida` escape's `a=000` as true r0 preserves the useful 2-word absolute form `ldr d, [#addr16]`. Costs: a decode special case (`op` is ldr/str, `a==000`, `b` not escape), and sp arithmetic remains 2-word — pair with the fp convention or accept 2-word frame setup in prologues.

Option 2 was chosen because it is the only one that also makes sp *arithmetic*
(`sub sp, sp, #n`) one word; the memory quadrant's `[sp + #imm7]` form then adds
reach on top. Option 1 remains available as a per-function convention if a frame
pointer is ever wanted, options 3 and 4 are obsolete.

### Synthesizing branches: `jal` and retiring the long-branch block

**Decided: adopted, both forms; lr = r6 by convention.** Rationale below.

The pre-`jal` ISA noted that its `L=0` long branches were synthesizable via `addnw` to
pc. The linking form was synthesizable too, because reading `pc` as an operand yields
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
- `jal r6, pc, #imm16` — 2 words, pc-relative (same as `bl #imm`; the
  position-independent far call, which is why the reclaim keeps a-special + imm16)
- `ret` is `jal r0, r6, #0` — 1 word (d = r0 discards the link; this is the plain jump)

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

**Decided: adopted, with byte forms in the general form only** (`110LM` + `1110L`,
`1111x` held for mul/div). Rationale below.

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

### Reclaiming the `b` field: a stricter escape

**Decided: proceeds** — its prerequisites (sp = r7, `jal`) are decided. Rationale
below.

Could the `11ida` escape be restricted (e.g. forbid d and a special simultaneously) to
win encodings back? On the *current* ISA, no — walking all 8 combos against real uses:

| combo   | i,d,a           | carries today                                  |
|---------|-----------------|------------------------------------------------|
| `11000` | b=0, all normal | **dead** (≡ imm `#0`)                          |
| `11001` | a special       | `mov rX, sp`, `mov rX, cr`                     |
| `11010` | d special       | `mov sp, rX`, `mov cr, rX`                     |
| `11011` | both            | **`ret`** (`addnw pc, lr`)                     |
| `11100` | imm16           | `mov/add rX, #imm16` — hot                     |
| `11101` | imm16, a special| `add rX, sp, #imm16`, `adr` (pc+imm)           |
| `11110` | imm16, d special| `mov sp, #imm16` (boot) — rare                 |
| `11111` | imm16, both     | `sub sp, sp, #imm16` — frame allocation        |

Seven of eight earn their keep, and the "both special" combos a strictness rule would
forbid include `ret` and frame allocation. The cross-product is efficient precisely
because pc/lr/sp/cr are second-class citizens everything needs to touch.

**But the proposals above evaporate the demand.** Each first-classing decision deletes
rows from that table:

- **sp = r7** kills the sp uses of `11101`/`11110`/`11111` — and makes small frame
  allocation one word (`sub r7, r7, #imm4`), a bonus no other option provides.
- **lr = r6 convention** (jal world): `ret` becomes `addnw pc, r6` — d-special only.
- **`jal` with `d = r0`** is a link-discarded computed jump, subsuming `mov pc, rX`.
- **Memory-quadrant literal pools** (`ldr rX, [pc + #imm7]`) cover the short-reach
  `adr` cases.

After the full program, the surviving escape customers are **cr** (flag save/restore,
future interrupt handlers), future special regs 4-7, and — because position
independence is a requirement — **pc as a read operand with an imm16**: the far call
`jal r6, pc, #imm16` and full-reach `adr`. So the escape becomes an mrs/msr-style pair
that keeps its `i` bit: a-special or d-special, with b either 0 or the next word.

One more free lunch: in register mode `10BBB`, `b = r0` is redundant (≡ imm `#0`), so
`10000` can be redefined as "b = next-word imm16, normal regs" — absorbing the hot
`11100` traffic at the same 2-word cost. (Note imm4 cannot shrink to help further:
shifts need the full unsigned 0-15 range.) The reclaimed layout:

```
0XXXX   imm4                    (16)  unchanged
10BBB   reg r1-r7               (7)   BBB != 0
10000   imm16 in next word      (1)   was dead b=r0; replaces escape i=1, normal regs
110is   special access          (4)   s: a-special (read) / d-special (write)
                                      i: b = 0 / b = imm16 in next word
111xx   free                    (4)
```

**Four freed b-mode encodings**, usable across every ALU-format op — higher-leverage
space than opcode slots. Candidates to hold them for: post-increment / pre-decrement
modes for the memory quadrant's general form (`ldr d, [rA]+`, the word-string enabler;
caveat: base writeback plus load destination is two GPR writes, so it wants the
push/pop-style multi-cycle path rather than a second write port), or a wider-immediate
mode. Best not spent yet — free b-modes are the most flexible currency this encoding
has.

**Sequencing matters:** the reclaim is downstream of the first-classing decisions, not
a move that can be made first — reclaiming `111xx` before committing to sp=r7 / jal
would force re-expanding the escape. The only cheap step now is reserving the dead
`11000`. Patterns like `add rX, sp, #imm16` are either one-word (`imm4`) or use the
imm16 mode once sp is a normal register.

### Post-program budget: room for mul/div and interrupts

**Decided: option 1's middle layout** — `11110`/`11111` are held for mul/div. The
interrupt sketch is not yet decided.

What remains once sp = r7, `jal`, the memory quadrant and the b-field reclaim have
all landed:

| resource                                   | free                  | suited to                              |
|--------------------------------------------|-----------------------|----------------------------------------|
| ALU-format top-level slots (`OOOOO DDD AAA bbbbb`) | **0-1**       | mul/div — the pinch                    |
| `10 1111` block (10-bit payload, 1024 enc.) | all of it            | reti/wfi/halt, or a 2-register format  |
| special reg slots                          | 6 of 8 (only pc, cr used) | epc, saved cr, int status, ivec, banked isp |
| b-mode encodings                           | 4 x every ALU-format op | addressing modes only                |
| push/pop bit 9 (`S` went to r0)            | 1                     | push/pop of epc / saved cr for nesting |

The slot count is 0 because `11xxx` is fully consumed by `11 L B M` with the byte
forms kept, `01100` goes to the general `jal`, and `01101` to `jal #simm11`. It becomes
1 if `jal #simm11` is instead placed in the `10 1111` block as `10 1111 oooooooooo`
(+-512 words, the same reach as `b<cond>`), which returns `01101`.

**mul/div** want the real 3-operand format — `mul r1, r2, #10` with imm4 is a genuine
use, and the b-mode decoder comes for free — so they need ALU-format slots. Three ways
to find them:

1. **Trim the byte forms** (the doc's existing deferral, made precise): `110LM` word
   forms (4 slots) + `1110L` byte *general form only* (2 slots; sp/pc-relative byte
   access is the rarest case) + `1111x` free (2 slots) for mul and div. Dropping bytes
   entirely leaves `111xx` = 4 slots: mul, mulh, div, rem.
2. **2-operand mul/div in `10 1111`**: `10 1111 PPPP AAA BBB` gives 16 sub-ops over
   two registers. `mul a, b` (a = a*b) is the original-ARM shape; it loses the
   immediate operand, which compilers mostly strength-reduce away anyway.
3. **Relocate `jal #simm11`** into `10 1111` as above and take `01101` for mul; div via
   option 1 or 2.

Option 1's middle layout is the recommended one: bytes from sp/pc-relative bases are
not worth two full slots, and mul/div get the format they deserve.

**Interrupts cost no opcodes.** The pieces are special registers plus encodings the ISA
already has:

- **Entry**: hardware pushes `cr` then `pc` (matching the existing push order) and
  clears an interrupt-enable bit that lives in `cr` — the "future generic control
  register" role it is already documented for.
- **Return**: `pop {cr, pc}`, already encodable via the PLSC `C` + `P` bits. IE and pc
  are restored inside one uninterruptible multi-cycle instruction, so it is atomic;
  `reti` is a pseudo-instruction.
- **Enable/disable**: `crset`/`crclr` of the IE bit — one word. (The alu route
  cannot do this in one word: with cr as an operand the b field is consumed by the
  escape, so `or cr, cr, #1` would be two words even if d and a could both be special.)
- **Setup**: ivec base and status in special regs 4-7; once sp = r7 frees slot 2, it
  becomes a banked interrupt sp.
- **wfi/halt**: two encodings in the `10 1111 1` block.

One interaction: with `jal` making lr a convention (r6), a handler cannot rely on an
architectural lr, so the stack-push entry model is the one that composes with the rest
of the program. A banked epc/ecr model would instead need a real `reti` to restore both
atomically — one encoding in `10 1111`, still cheap.

---

## Field notes: the monitor

`src/monitor.asm` is the first program of any size: 218 instructions in 291 words, plus
strings. What writing it cost, largest first.

**Assembler (tooling, not ISA):**

- **Forward `call`/`jmp` is always the long form.** Sizing is one pass and a forward
  label is unresolved then, so `call` falls back to `jal r6, pc, #imm16`. 31 of the
  monitor's 35 calls are forward and take two words, though every target is within
  `jal #simm11` reach; the 4 backward ones are one word. That is 31 words, 11% of the
  code. Proposal: relaxation (start short, lengthen what
  doesn't fit, repeat until stable).
- **No character literals.** `'d'` parses as a string, so the command table says
  `.word 0x64 ; d` and the code says `mov r1, 0x3a ; ':'`.
- **No string escapes, and `.word` takes one value.** CR LF, and the backspace-space-
  backspace sequence, are runs of `.word` lines between `.ascii` pieces.
- **No `.org` and no space reservation.** The line buffer and stack sit at `#define`d
  addresses. A program can't be assembled for a load address either, so code loaded at
  0x1000 must be position independent.
- **`mov d, label` is absolute and silent.** It is the easy way to lose position
  independence; `adr` is the PIC form.
- `#define X 1 ; comment` pastes the comment into every use. It works only because
  `;` ends the line, and it would break inside an expression.
- No local labels, hence `getline_loop`, `gethex_space` and the like.

**ISA:**

- **Immediates of -8..7.** 25 of the 73 two-word instructions are an ALU op whose
  only reason for the second word is a character constant or a small mask: `cmp r1, 13`
  / `10` / `8` / `127` / `32`, `sub r3, 0x30`, `or r3, 0x20`, `and r1, r4, 15`,
  `mov r1, 16`. A byte immediate for `cmp`/`mov` would be the biggest density win for
  text handling, but there is no opcode room for it short of the mul/div slots. Noted
  only; no proposal.
- **`uxtb` is two words** (`and d, #0x00ff`). It comes up on every I/O byte.
- **`ldr` sets no flags.** `getc` spends a `movs r1, r1` to test the receive valid bit,
  which sits in bit 15 so the test is `movs` + `bpl`.

**What worked well:**

- push/pop lists make a whole frame one word each way: `push {r4, r5, lr}` /
  `pop {r4, r5, pc}`.
- `jal r6, r2, #1` into a table of `b handler` entries is a position-independent
  dispatch table.
- `jal r6, r0, #n` is a one-word absolute call to addresses 0-7, which is where the
  monitor puts its vectors (putc, getc, ...).
- `ror r4, r4, #12` brings the next nibble down in one word for hex output.

---

## Minor / Cosmetic

- The `11xxx` opcode space is now the memory quadrant, with `11110`/`11111` held
  for multiply and divide (see Decisions).
- The escape combination `11ida = 11000` (i=0, d=0, a=0) is redundant with immediate
  `#0`, as is `b = r0` in register mode — see the b-field reclaim section above for
  the full accounting; reserving `11000` is the only step worth taking early.
- Shift immediates being unsigned 4-bit means `ror #8` (byte swap) is a single word —
  a nice property worth preserving through any encoding changes.
- `ldrb`/`strb` exist only in the general `[rA + b]` form with true byte addresses
  (see Decisions); byte reach is the low 32K words, which covers any real build.
- No interrupt/exception mechanism is described at the ISA level, making the CPU
  unsuitable for any OS or interrupt-driven use without out-of-band additions. The
  post-program budget section sketches a zero-opcode design (push cr/pc on entry,
  `pop {cr, pc}` to return, IE bit in cr).
