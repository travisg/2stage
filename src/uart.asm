// output a character to the UART
// the uart is mapped at 0xf000
// a character can be sent by writing to 0xf000
// the fifo status can be read from 0xf001

start:
    mov     sp, 0x8000
    mov     r1, 0xd
    call    outchar
    mov     r1, 0xa
    call    outchar

    mov     r2, string

loop:
    ldr     r1, r2
    cmp     r1, 0
    beq     start
    add     r2, 1

    call    outchar
    b       loop

// args: r1 character
// trashes: r4, r5
outchar:
    mov     r4, 0xf000
wait_fifo:
    ldr     r5, r4, 1
    and     r5, 0xff
    beq     wait_fifo

    str     r1, r4
    ret

string:
.asciiz "hello"
