#define REG_DEF r3
#define MY_CONST 0x1234
#define ADD_MACRO(d, a, b) addnw d, a, b

; Comprehensive assembler test suite
start:
    ; 1. NOP
    nop

    ; 2. ALU instructions with 3 registers
    addnw r1, r2, r3
    add r1, r2, r4
    adc r1, r2, r5
    sub r1, r2, r6
    sbc r1, r2, r7
    and r1, r2, REG_DEF
    or r1, r2, r0
    xor r1, r2, r3
    lsl r1, r2, r4
    lsr r1, r2, r5
    asr r1, r2, r6
    ror r1, r2, r7

    ; 3. ALU instructions with 2 registers (dest == a)
    addnw r1, r2
    add r2, r3
    adc r3, r4
    sub r4, r5
    sbc r5, r6
    and r6, r7
    or r7, r1
    xor r1, r3
    lsl r2, r4
    lsr r3, r5
    asr r4, r6
    ror r5, r7

    ; 4. ALU instructions with 1 register (dest == a == b)
    addnw r1
    add r2
    adc r3
    sub r4
    sbc r5
    and r6
    or r7
    xor r1
    lsl r2
    lsr r3
    asr r4
    ror r5

    ; 5. ALU instructions with small immediates (-8 to 7)
    addnw r1, r2, 5
    add r2, r3, -3
    sub r3, r4, 0
    and r4, r5, 7
    xor r5, r6, -7
    or r5, r6, -8
    lsl r1, r2, 15

    ; 6. ALU instructions with 16-bit immediates (b mode 10000)
    addnw r1, r2, 8
    add r2, r3, -9
    sub r3, r4, MY_CONST
    and r5, r6, 0xffff
    or r6, r7, 0x8000
    xor r7, r1, -32768
    lsl r1, r2, 16

    ; 7. Special registers (pc, cr) through the 110is escape, and the sp/lr aliases
    addnw r1, pc, 0
    addnw r1, pc, 10
    addnw r1, cr, 0
    addnw r1, cr, 50
    add r1, cr, 1
    addnw cr, r1, 0
    addnw cr, r1, 40
    addnw sp, r1, 0
    addnw r1, sp, 10
    addnw sp, sp, 20
    addnw lr, r1, 10
    addnw r1, lr, 20
    mov r7, sp
    mov r6, lr

    ; 8. Word loads and stores, general form
    ldr r1, r2, r3
    ldr r1, r2, 4
    ldr r1, r2, -4
    ldr r1, r2, 500
    ldr r1, r2
    ldr r1, 0x1000
    ldr r1, label_data
    ldr r1, sp, r2
    ldr r1, sp, -4
    ldr r1, sp, 128
    ldr r1, pc, 500
    str r1, r2, r3
    str r1, r2, 4
    str r1, r2, -4
    str r1, r2, 500
    str r1, r2
    str r1, 0x1000
    str r1, label_data
    str r1, sp, r2
    str r1, sp, -4
    str r1, sp, 128
    str r1, pc, 500

    ; 8b. Word loads and stores, sp/pc-relative imm7 form
    ldr r1, sp, 0
    ldr r1, sp, 20
    ldr r1, sp, 127
    ldr r7, sp, 3
    ldr r1, pc, 0
    ldr r1, pc, 127
    ldr r1, pc, lit
    str r1, sp, 0
    str r1, sp, 20
    str r1, sp, 127
    str r7, sp, 3
    str r1, pc, 0
    str r1, pc, 127
    str r1, pc, lit
    b skip_lit
lit:
    .word 0xbeef
skip_lit:

    ; 8c. Byte loads and stores
    ldrb r1, r2, r3
    ldrb r1, r2, 4
    ldrb r1, r2, -1
    ldrb r1, r2, 500
    ldrb r1, r2
    ldrb r1, 0x1000
    ldrb r1, sp, 3
    strb r1, r2, r3
    strb r1, r2, 4
    strb r1, r2, -1
    strb r1, r2, 500
    strb r1, r2
    strb r1, 0x1000
    strb r1, sp, 3

    ; 9. Short conditional branches (testing all 16 conditions, forward and backward)
backward_target:
    beq backward_target
    bne forward_target
    bcs backward_target
    bhs forward_target
    bcc backward_target
    blo forward_target
    bmi backward_target
    bpl forward_target
    bvs backward_target
    bvc forward_target
    bhi backward_target
    bls forward_target
    bge backward_target
    blt forward_target
    bgt backward_target
    ble forward_target
    b   backward_target
forward_target:

    ; 10. jal, general and short forms
    jal r6, r1, r2
    jal r6, r1, 4
    jal r6, r1, -4
    jal r6, r1
    jal r0, r1
    jal r6, r0, 0x3000
    jal r6, r0, start
    jal r6, pc, 0x100
    jal r6, pc, -0x100
    jal start
    jal forward_jal
    jal -5
    jal 5
forward_jal:

    ; 11. Pseudo instructions
    nop
    mov r1, r2
    mov r1, 1234
    mov r1, 0
    mov r1
    movs r1, r2
    movs r1, 1234
    movs r1, 0
    movs r1
    clr r1
    neg r1, r2
    neg r1
    inc r1, r2
    inc r1
    dec r1, r2
    dec r1
    incnw r1, r2
    incnw r1
    decnw r1, r2
    decnw r1
    not r1, r2
    not r1
    uxtb r1, r2
    uxtb r1
    rol r1, r2, 3
    rol r1, 5
    cmp r1, r2
    cmp r1, 10
    cmn r1, r2
    cmn r1, 10
    tst r1, r2
    tst r1, 10
    teq r1, r2
    teq r1, 10
    mrs r1, cr
    mrs r1, pc
    msr cr, r1
    msr cr, 0
    msr cr, 0x10
    adr r1, start
    adr r1, label_data

    ; 11b. Control flow pseudo instructions: short when the target is in reach, forward ones included
    jmp r1
    jmp start
    jmp far_target
    jmp 4
    call r1
    call start
    call far_target
    ret
far_target:

    ; 12. Constant Math Expressions
    add r1, (1 << 4) + 5
    ldr r2, r3, (0x10 * 2) - 1
    add r3, r4, ~0x0F
    .word (100 / 4) | (1 << 7)

    ; 12b. Character literals are numbers, escapes included
    cmp r1, 'a'
    cmp r1, '\r'
    mov r2, '0' + 9
    sub r3, 'a' - 10
    .word ';'
    .word '"'
    .word '\''
    .word '\\'
    .word '\n'
    .word '\t'
    .word '\b'
    .word '\0'
    .word '\x7f'
    .word ' '

    ; 13. Macros
    ADD_MACRO(r1, r2, r3)

    ; 13b. A run of defines long enough that cpp would emit a line marker after it
#define D1 1
#define D2 2
#define D3 3
#define D4 4
#define D5 5
#define D6 6
#define D7 7
#define D8 8
#define D9 9

    ; 15. Register Encoding Validation
    ; Test GPRs (r0-r7) in dest position:
    addnw r0, r1, r2
    addnw r1, r1, r2
    addnw r2, r1, r2
    addnw r3, r1, r2
    addnw r4, r1, r2
    addnw r5, r1, r2
    addnw r6, r1, r2
    addnw r7, r1, r2

    ; Test GPRs (r0-r7) in A position:
    addnw r1, r0, r2
    addnw r1, r1, r2
    addnw r1, r2, r2
    addnw r1, r3, r2
    addnw r1, r4, r2
    addnw r1, r5, r2
    addnw r1, r6, r2
    addnw r1, r7, r2

    ; Test GPRs (r0-r7) in B position (r0 encodes as immediate 0):
    addnw r1, r2, r0
    addnw r1, r2, r1
    addnw r1, r2, r2
    addnw r1, r2, r3
    addnw r1, r2, r4
    addnw r1, r2, r5
    addnw r1, r2, r6
    addnw r1, r2, r7

    ; Test special registers in dest position (addnw only) and in A position:
    addnw cr, r1, 0
    addnw r1, pc, 0
    addnw r1, cr, 0

    ; 16. push/pop
    push {r1}
    push {r0}
    push {r0, r1, r2, r3, r4, r5, r6, r7}
    push {lr}
    push {sp}
    push {r1, r2, cr, pc}
    push {cr}
    push {pc}
    push r1, r2
    pop {r1}
    pop {r0}
    pop {r0, r7}
    pop {pc}
    pop {cr, pc}
    pop {r1, r2, r3, r4, r5, r6, r7, cr, pc}
    pop r4, r5

    ; 17. cr bit set/clear
    crset 1
    crset 0xff
    crclr 0x80
    crclr 0

    ; 14. Data directives
label_data:
    .word 0x55aa
    .word label_data
    .word (start + 0x10)

    .ascii "Test"
    .asciiz "Zero"
    .asciib "Pack"
    .asciibz "Term"
    .word 1, -2, label_data, 'x', far_target + 1
    .asciiz "a\r\n\t\"\\\x80\0b"
    .asciib "\b\x7f"

    ; 15. Bracketed memory operands (same encodings as the comma form)
    ldr r1, [r2 + r3]
    ldr r1, [r2 - 4]
    ldr r1, [r2 + #500]
    ldr r1, [r2]
    ldr r1, [0x1000]
    ldr r1, [sp + 20]
    ldr r1, [pc + lit]
    str r1, [sp]
    ldrb r2, [r1 + r3]
    strb r3, [r1 + 2]
