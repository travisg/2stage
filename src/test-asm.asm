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

    ; 5. ALU instructions with small immediates (-7 to 7)
    addnw r1, r2, 5
    add r2, r3, -3
    sub r3, r4, 0
    and r4, r5, 7
    xor r5, r6, -7

    ; 6. ALU instructions with large/16-bit immediates
    addnw r1, r2, 8
    add r2, r3, -8
    sub r3, r4, MY_CONST
    and r5, r6, 0xffff
    or r6, r7, 0x8000
    xor r7, r1, -32768

    ; 7. ALU instructions with special registers (sp, lr, pc, cr)
    addnw sp, r1, 0
    addnw r1, sp, 10
    addnw sp, sp, 20
    addnw lr, r1, 10
    addnw r1, lr, 20
    addnw pc, r1, 30
    addnw cr, r1, 40
    addnw r1, cr, 50

    ; 8. Load/Store instructions
    ldr r1, r2, r3
    ldr r1, r2, 4
    ldr r1, r2, -4
    ldr r1, r2, 500
    ldr r1, r2
    ldr r1, 0x1000
    ldr r1, label_data
    ldr sp, r1, 10
    ldr r1, sp, 20
    str r1, r2, r3
    str r1, r2, 4
    str r1, r2, -4
    str r1, r2, 500
    str r1, r2
    str r1, 0x1000
    str r1, label_data
    str sp, r1, 10
    str r1, sp, 20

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

    ; 10. Long branches (including linking branches and registers)
    b   0x2000
    b   start
    bl  0x3000
    bl  start
    b   r1
    bl  r2
    b   lr
    bl  lr
    b   sp
    bl  sp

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
    jmp r1
    jmp start
    jmp 0x4000
    call r1
    call start
    call 0x4000
    ret

    ; 12. Constant Math Expressions
    add r1, (1 << 4) + 5
    ldr r2, r3, (0x10 * 2) - 1
    add r3, r4, ~0x0F
    .word (100 / 4) | (1 << 7)

    ; 13. Macros
    ADD_MACRO(r1, r2, r3)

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

    ; Test GPRs (r0-r7) in B position:
    addnw r1, r2, r0
    addnw r1, r2, r1
    addnw r1, r2, r2
    addnw r1, r2, r3
    addnw r1, r2, r4
    addnw r1, r2, r5
    addnw r1, r2, r6
    addnw r1, r2, r7

    ; Test Special registers (pc, lr, sp, cr) in dest position (with immediate B):
    addnw pc, r1, 0
    addnw lr, r1, 0
    addnw sp, r1, 0
    addnw cr, r1, 0

    ; Test Special registers (pc, lr, sp, cr) in A position (with immediate B):
    addnw r1, pc, 0
    addnw r1, lr, 0
    addnw r1, sp, 0
    addnw r1, cr, 0

    ; 14. Data directives
label_data:
    .word 0x55aa
    .word label_data
    .word (start + 0x10)

    .ascii "Test"
    .asciiz "Zero"
    .asciib "Pack"
    .asciibz "Term"
