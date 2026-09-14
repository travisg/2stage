// Emulator smoke test: exercises each instruction family and halts at the end
// with a branch to self.
start:
    nop
    mov sp, 0x8000          // stack below the top of RAM

    // basic alu
    mov r2, 1
    add r3, r2, 4
    addnw r5, r2, 3
    sub r4, r2, 1           // sets Z

    // sbc logic
    mov r1, 0
    mov r2, 1
    sub r3, r1, r2          // r3 = 0 - 1 = -1, C = 0 (borrow)
    sbc r4, r1, r1          // r4 = 0 - 0 + C - 1 = -1

    // shift carry logic
    mov r1, 0x8000
    lsl r2, r1, 1           // r2 = 0, C = 1 (bit 15 shifted out)
    mov r3, 0
    adc r4, r3, r3          // r4 = 0 + 0 + C = 1
    asr r1, 1               // r1 = 0xc000

    // special registers through mrs/msr, pc-relative address generation
    mrs r1, cr
    msr cr, r1
    mrs r1, pc
    adr r2, start
    crset 1                 // control byte bit ops leave the flags alone
    crclr 1

    // word loads and stores
    mov r3, 0x99
    mov r2, data
    ldr r1, r2, 0
    ldr r1, r2
    str r3, r2, 1
    ldr r1, r2, 1           // r1 = 0x99
    ldr r1, data2           // absolute address
    ldr r1, pc, lit         // pc-relative literal pool
    b skip_lit
lit:
    .word 0xbeef
skip_lit:

    // stack-relative forms
    sub sp, 4               // 4 word frame
    str r3, sp, 2
    ldr r1, sp, 2           // r1 = 0x99
    add sp, 4

    // byte loads and stores
    mov r2, bytes
    lsl r2, 1               // word pointer -> byte pointer
    ldrb r1, r2, 0          // r1 = 0x34 (low byte)
    ldrb r1, r2, 1          // r1 = 0x12 (high byte)
    mov r3, 0x5a
    strb r3, r2, 1
    ldr r1, bytes           // r1 = 0x5a34

    // push/pop round trip
    push {r1, r2, r3}
    clr r1
    clr r2
    clr r3
    pop {r1, r2, r3}

    // computed jump, fall-through jump, short and absolute calls
    mov r2, here
    jmp r2
here:
    jal r0, pc              // equivalent to branching to the next instruction
    call func
    jal r6, r0, func2

    // bounded count loop
    mov r2, 0
    mov r3, 1
    mov r4, 0x8000
    mov r5, 0x8000
loop:
    call count_loop_func

    inc r2

    lsl r3, 1
    ror r4, 1
    lsr r5, 1

    cmp r2, 4
    bne loop

die:
    b die

    // busy count r1 from 0 to 0xffff; when it wraps to 0, Z is set and bne falls through
count_loop_func:
    clr r1
count_loop:
    inc r1
    bne count_loop
    ret

    // non-leaf: saves the link register, calls a leaf, returns through pop
func:
    push {lr}
    mov r5, lr
    call leaf
    pop {pc}

func2:
    ret

leaf:
    ret

data:
    .word 0x11
data2:
    .word data
bytes:
    .word 0x1234

text:
    .asciiz "this is a test"
