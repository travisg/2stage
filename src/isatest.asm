// Differential test: every instruction class leaves its results in memory from
// RES upward so the final memory images of the emulator and the RTL simulator
// can be compared word for word (make -C rtl check). Ends with a branch to self.
// Values in the comments are what a correct implementation stores.

#define RES 0x800

start:
    mov sp, 0x8000

    // 1. b modes: imm4, imm16, register
    mov r1, 5
    mov r2, -8
    mov r3, 0x1234
    add r4, r1, r2
    str r4, RES + 0             // fffd
    add r4, r1, 0x1000
    str r4, RES + 1             // 1005
    sub r4, r3, r1
    str r4, RES + 2             // 122f
    mov r4, r0
    str r4, RES + 3             // 0000, b = r0 is immediate 0
    add r0, r1, r2
    mrs r4, cr
    str r4, RES + 4             // 8000, N set by the discarded add

    // 2. flags: NZCV in cr[15:12]
    mov r1, 0x7fff
    add r2, r1, 1
    mrs r3, cr
    str r3, RES + 5             // 9000, N V
    cmp r1, r1
    mrs r3, cr
    str r3, RES + 6             // 6000, Z C
    mov r1, 0
    sub r2, r1, 1
    mrs r3, cr
    str r3, RES + 7             // 8000, N, borrow
    mov r1, 1
    cmp r1, 0
    adc r2, r1, r1
    str r2, RES + 8             // 0003, adc takes C = 1
    cmp r1, 2
    sbc r2, r1, 0
    str r2, RES + 9             // 0000, sbc with borrow
    mov r1, 1
    cmp r1, 0
    sbc r2, r1, 0
    str r2, RES + 10            // 0001, sbc without borrow
    add r2, r1, 1
    str r2, RES + 11            // 0002, add ignores C

    // 3. logic and shifts
    mov r1, 0xf0f0
    and r2, r1, 0x0ff0
    str r2, RES + 12            // 00f0
    or r2, r1, 0x0f00
    str r2, RES + 13            // fff0
    xor r2, r1, 0xffff
    str r2, RES + 14            // 0f0f
    lsl r2, r1, 4
    str r2, RES + 15            // 0f00
    mrs r3, cr
    str r3, RES + 16            // 2000, C from bit 12
    lsr r2, r1, 4
    str r2, RES + 17            // 0f0f
    mrs r3, cr
    str r3, RES + 18            // 0000, C from bit 3
    asr r2, r1, 4
    str r2, RES + 19            // ff0f
    ror r2, r1, 4
    str r2, RES + 20            // 0f0f
    mov r3, 8
    lsl r2, r1, r3
    str r2, RES + 21            // f000
    mov r1, 0x1234
    ror r2, r1, 8
    str r2, RES + 22            // 3412
    lsl r2, r1, 16
    str r2, RES + 23            // 0000
    mrs r3, cr
    str r3, RES + 24            // 4000, Z, C = bit 0
    lsr r2, r1, 0
    mrs r3, cr
    str r3, RES + 25            // 0000, shift by 0 keeps C; N Z follow the result
    mov r1, 0x8001
    asr r2, r1, 20
    str r2, RES + 26            // ffff
    mrs r3, cr
    str r3, RES + 27            // a000, N C

    // 4. special registers
    adr r1, start
    str r1, RES + 28            // 0000
pc_probe:
    mrs r1, pc
    str r1, RES + 29            // pc_probe + 1
    add r1, pc, 0x100
    str r1, RES + 30            // pc_probe + 5 + 0x100
    msr cr, 0x0f
    crset 0xf0
    crclr 0x0f
    mrs r1, cr
    str r1, RES + 31            // 00f0
    add r1, r1, 0
    mrs r1, cr
    str r1, RES + 32            // 00f0, flags cleared, control byte kept
    mov r2, 0x9080
    msr cr, r2
    mrs r1, cr
    str r1, RES + 33            // 9080
    msr cr, 0

    // 5. memory
    mov r1, data
    ldr r2, r1, 0
    str r2, RES + 34            // 1111
    ldr r2, r1, 1
    str r2, RES + 35            // 2222
    mov r3, 1
    ldr r2, r1, r3
    str r2, RES + 36            // 2222
    str r2, r1, 2
    ldr r2, data + 2
    str r2, RES + 37            // 2222
    ldr r2, r1, -1
    str r2, RES + 38            // word before data
    sub sp, 8
    str r1, sp, 0
    str r2, sp, 7
    ldr r3, sp, 7
    str r3, RES + 39            // word before data
    ldr r3, sp, 0
    str r3, RES + 40            // data
    mov r3, 7
    ldr r4, sp, r3
    str r4, RES + 41            // word before data
    ldr r4, sp, 128
    str r4, RES + 42            // whatever is at sp + 128
    add sp, 8
    ldr r2, pc, lit1
    str r2, RES + 43            // beef
    b skip_lit
lit1:
    .word 0xbeef
skip_lit:
    mov r1, bytes
    lsl r1, 1
    ldrb r2, r1, 0
    str r2, RES + 44            // 0034
    ldrb r2, r1, 1
    str r2, RES + 45            // 0012
    mov r3, 0xaa
    strb r3, r1, 0
    mov r3, 0xbb
    strb r3, r1, 1
    ldr r2, bytes
    str r2, RES + 46            // bbaa
    mov r3, 1
    ldrb r2, r1, r3
    str r2, RES + 47            // 00bb
    mov r3, 0x1cc
    strb r3, r1, 2
    ldr r2, bytes + 1
    str r2, RES + 48            // 00cc, only the low 8 bits of d are stored
    ldrb r2, r1, 3
    str r2, RES + 49            // 0000

    // 6. push/pop
    mov r1, 0x1111
    mov r2, 0x2222
    mov r3, 0x3333
    mov r4, 0x4444
    push {r1, r2, r3, r4}
    str sp, RES + 50            // 7ffc
    clr r1
    clr r2
    clr r3
    clr r4
    ldr r1, sp, 0
    str r1, RES + 51            // 1111, lowest register at the lowest address
    ldr r1, sp, 3
    str r1, RES + 52            // 4444
    pop {r1, r2, r3, r4}
    str r1, RES + 53            // 1111
    str r4, RES + 54            // 4444
    str sp, RES + 55            // 8000
    push {r0, r1}
    pop {r2, r3}
    str r2, RES + 56            // 0000, push r0 stores a zero word
    str r3, RES + 57            // 1111
    msr cr, 0x5a
    push {cr}
    msr cr, 0
    pop {cr}
    mrs r1, cr
    str r1, RES + 58            // 005a
    push {sp}
    pop {r2}
    str r2, RES + 59            // 8000, push sp stores the pre-push value
    str sp, RES + 60            // 8000
    mov r1, 0x7000
    push {r1}
    pop {sp}
    str sp, RES + 61            // 7000, popped value replaces the counter
    mov sp, 0x8000
    adr r1, pop_pc_ret
    push {r1}
    pop {pc}
    mov r2, 0xbad
    b pop_pc_done
pop_pc_ret:
    mov r2, 0x600d
pop_pc_done:
    str r2, RES + 62            // 600d
    adr r1, pop_crpc_ret
    mov r2, 0x0077
    push {r1}
    push {r2}
    pop {cr, pc}
    mov r3, 0xbad
    b pop_crpc_done
pop_crpc_ret:
    mrs r3, cr
pop_crpc_done:
    str r3, RES + 63            // 0077
    msr cr, 0x33
push_cr_pc:
    push {cr, pc}
    pop {r1, r2}
    str r1, RES + 64            // 0033
    str r2, RES + 65            // push_cr_pc + 1
    msr cr, 0
    push {r1, r2, r3, r4, r5, r6, r7, cr}
    pop {r1, r2, r3, r4, r5, r6, r7, cr}
    // r7 popped its own pushed value, so sp is back where it started
    str sp, RES + 66            // 8000

    // 7. jal
    jal r6, r0, fn1
    str r1, RES + 67            // 0f01
    call fn2
    str r1, RES + 68            // 0f02
    jal r5, pc, fn3
    str r1, RES + 69            // 0f03
    mov r1, fn4
    jal r6, r1, 0
    str r2, RES + 70            // 0f04
    mov r1, fn5 - 2
    jal r6, r1, 2
    str r2, RES + 71            // 0f05
    call fn_link
    str r1, RES + 72            // address of this str
    mov r6, 0x1234
    jal r0, r0, jump_target
    mov r6, 0xbad
jump_target:
    str r6, RES + 73            // 1234, jal r0 discards the link
    b over_back_fn
back_fn:
    mov r1, 0xbac
    ret
over_back_fn:
    call back_fn
    str r1, RES + 74            // 0bac
    jmp far_target
    mov r1, 0xbad
far_target:
    mov r1, 0xfa4
    str r1, RES + 75            // 0fa4
    call outer
    str r1, RES + 76            // 0f10
    jal r6, r0, fn_far
    str r1, RES + 77            // 0f11

    // 8. loop with a backward taken branch
    mov r1, 0
    mov r2, 5
loop:
    inc r1
    dec r2
    bne loop
    str r1, RES + 78            // 0005

    // 9. conditional branches, every condition under four flag states
    // Z0 C1 N0 V0
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    beq t0
    b d0
t0:
    mov r1, 1
d0:
    str r1, RES + 80
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bne t1
    b d1
t1:
    mov r1, 1
d1:
    str r1, RES + 81
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bcs t2
    b d2
t2:
    mov r1, 1
d2:
    str r1, RES + 82
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bcc t3
    b d3
t3:
    mov r1, 1
d3:
    str r1, RES + 83
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bmi t4
    b d4
t4:
    mov r1, 1
d4:
    str r1, RES + 84
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bpl t5
    b d5
t5:
    mov r1, 1
d5:
    str r1, RES + 85
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bvs t6
    b d6
t6:
    mov r1, 1
d6:
    str r1, RES + 86
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bvc t7
    b d7
t7:
    mov r1, 1
d7:
    str r1, RES + 87
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bhi t8
    b d8
t8:
    mov r1, 1
d8:
    str r1, RES + 88
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bls t9
    b d9
t9:
    mov r1, 1
d9:
    str r1, RES + 89
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bge t10
    b d10
t10:
    mov r1, 1
d10:
    str r1, RES + 90
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    blt t11
    b d11
t11:
    mov r1, 1
d11:
    str r1, RES + 91
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bgt t12
    b d12
t12:
    mov r1, 1
d12:
    str r1, RES + 92
    mov r2, 5
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    ble t13
    b d13
t13:
    mov r1, 1
d13:
    str r1, RES + 93
    // Z0 C0 N1 V0
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    beq t14
    b d14
t14:
    mov r1, 1
d14:
    str r1, RES + 94
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bne t15
    b d15
t15:
    mov r1, 1
d15:
    str r1, RES + 95
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bcs t16
    b d16
t16:
    mov r1, 1
d16:
    str r1, RES + 96
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bcc t17
    b d17
t17:
    mov r1, 1
d17:
    str r1, RES + 97
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bmi t18
    b d18
t18:
    mov r1, 1
d18:
    str r1, RES + 98
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bpl t19
    b d19
t19:
    mov r1, 1
d19:
    str r1, RES + 99
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bvs t20
    b d20
t20:
    mov r1, 1
d20:
    str r1, RES + 100
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bvc t21
    b d21
t21:
    mov r1, 1
d21:
    str r1, RES + 101
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bhi t22
    b d22
t22:
    mov r1, 1
d22:
    str r1, RES + 102
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bls t23
    b d23
t23:
    mov r1, 1
d23:
    str r1, RES + 103
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bge t24
    b d24
t24:
    mov r1, 1
d24:
    str r1, RES + 104
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    blt t25
    b d25
t25:
    mov r1, 1
d25:
    str r1, RES + 105
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    bgt t26
    b d26
t26:
    mov r1, 1
d26:
    str r1, RES + 106
    mov r2, 3
    mov r3, 5
    cmp r2, r3
    mov r1, 0
    ble t27
    b d27
t27:
    mov r1, 1
d27:
    str r1, RES + 107
    // Z1 C1 N0 V0
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    beq t28
    b d28
t28:
    mov r1, 1
d28:
    str r1, RES + 108
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bne t29
    b d29
t29:
    mov r1, 1
d29:
    str r1, RES + 109
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bcs t30
    b d30
t30:
    mov r1, 1
d30:
    str r1, RES + 110
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bcc t31
    b d31
t31:
    mov r1, 1
d31:
    str r1, RES + 111
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bmi t32
    b d32
t32:
    mov r1, 1
d32:
    str r1, RES + 112
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bpl t33
    b d33
t33:
    mov r1, 1
d33:
    str r1, RES + 113
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bvs t34
    b d34
t34:
    mov r1, 1
d34:
    str r1, RES + 114
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bvc t35
    b d35
t35:
    mov r1, 1
d35:
    str r1, RES + 115
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bhi t36
    b d36
t36:
    mov r1, 1
d36:
    str r1, RES + 116
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bls t37
    b d37
t37:
    mov r1, 1
d37:
    str r1, RES + 117
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bge t38
    b d38
t38:
    mov r1, 1
d38:
    str r1, RES + 118
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    blt t39
    b d39
t39:
    mov r1, 1
d39:
    str r1, RES + 119
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    bgt t40
    b d40
t40:
    mov r1, 1
d40:
    str r1, RES + 120
    mov r2, 3
    mov r3, 3
    cmp r2, r3
    mov r1, 0
    ble t41
    b d41
t41:
    mov r1, 1
d41:
    str r1, RES + 121
    // Z0 C1 N0 V1
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    beq t42
    b d42
t42:
    mov r1, 1
d42:
    str r1, RES + 122
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bne t43
    b d43
t43:
    mov r1, 1
d43:
    str r1, RES + 123
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bcs t44
    b d44
t44:
    mov r1, 1
d44:
    str r1, RES + 124
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bcc t45
    b d45
t45:
    mov r1, 1
d45:
    str r1, RES + 125
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bmi t46
    b d46
t46:
    mov r1, 1
d46:
    str r1, RES + 126
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bpl t47
    b d47
t47:
    mov r1, 1
d47:
    str r1, RES + 127
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bvs t48
    b d48
t48:
    mov r1, 1
d48:
    str r1, RES + 128
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bvc t49
    b d49
t49:
    mov r1, 1
d49:
    str r1, RES + 129
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bhi t50
    b d50
t50:
    mov r1, 1
d50:
    str r1, RES + 130
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bls t51
    b d51
t51:
    mov r1, 1
d51:
    str r1, RES + 131
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bge t52
    b d52
t52:
    mov r1, 1
d52:
    str r1, RES + 132
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    blt t53
    b d53
t53:
    mov r1, 1
d53:
    str r1, RES + 133
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    bgt t54
    b d54
t54:
    mov r1, 1
d54:
    str r1, RES + 134
    mov r2, 0x8000
    mov r3, 1
    cmp r2, r3
    mov r1, 0
    ble t55
    b d55
t55:
    mov r1, 1
d55:
    str r1, RES + 135

    // 10. r0 is a sink; a two-word instruction followed by a branch
    mov r1, 0x55
    add r0, r1, 1
    mov r1, r0
    str r1, RES + 136            // 0000
    mov r1, 0x1234
    cmp r1, 0x1234
    beq two_word_ok
    mov r1, 0xbad
    b two_word_done
two_word_ok:
    mov r1, 0x7700
two_word_done:
    str r1, RES + 137            // 7700

    // 11. .asciibz packs two bytes per word, byte 0 in the low half
    mov r1, str_packed
    ldr r2, r1, 0
    str r2, RES + 138            // 6548
    lsl r1, 1
    ldrb r2, r1, 0
    str r2, RES + 139            // 0048
    ldrb r2, r1, 1
    str r2, RES + 140            // 0065
    ldrb r2, r1, 2
    str r2, RES + 141            // 0079
    ldrb r2, r1, 3
    str r2, RES + 142            // 0000, terminator

die:
    b die

fn1:
    mov r1, 0x0f01
    ret
fn2:
    mov r1, 0x0f02
    ret
fn3:
    mov r1, 0x0f03
    jal r0, r5, 0
fn4:
    mov r2, 0x0f04
    ret
fn5:
    mov r2, 0x0f05
    ret
fn_link:
    mov r1, r6
    ret
outer:
    push {lr}
    call inner
    add r1, 1
    pop {pc}
inner:
    mov r1, 0x0f0f
    ret
fn_far:
    mov r1, 0x0f11
    ret

    .word 0x5555
data:
    .word 0x1111
    .word 0x2222
    .word 0x0000
bytes:
    .word 0x1234
    .word 0x0000
str_packed:
    .asciibz "Hey"
