; 2stage monitor: a serial shell for looking at and changing memory.
;
; Memory, in words (the Nexys A7 has RAM up to 0x7fff):
;   0x0000-       the monitor; words 0-7 are the vectors below
;   0x1000-0x7dff free for programs written with m and run with g
;   0x7e00-0x7e4f line buffer
;   0x7e50-0x7fff stack, from 0x8000 down
;
; Vectors. Loaded code calls one in a single word with jal r6, r0, #n:
;   0 reset   1 putc   2 getc   3 puts   4 puthex   5 crlf   6 back to the prompt
;
; Calling convention: arguments and results in r1-r3 (a result in r1), which a
; call may change; r4 and r5 are preserved; r6 is the link register, r7 the stack.
; Strings are one character per word, zero terminated (.asciiz).
;
; Commands, with hex numbers:
;   d addr [count]   dump count words (default 16)
;   m addr word...   write words from addr
;   g addr           call addr, then print the r1 it returns
;   h or ?           help
; A command is a line in cmd_table and a line in help_text.
;
; The monitor is position independent: data is reached with adr, calls and
; branches are pc-relative, and cmd_table holds branches, not addresses.

#define UART        0xf000      ; read: bit 15 = valid, 7:0 = byte, pops; write: send 7:0
#define TX_READY    1           ; status (UART + 1) bits
#define RX_READY    2
#define LINEBUF     0x7e00
#define LINEMAX     79
#define STACK_TOP   0x8000

vectors:
    b       start
    b       putc
    b       getc
    b       puts
    b       puthex
    b       crlf
    b       prompt_reset
    nop

start:
    mov     sp, STACK_TOP
    adr     r1, banner
    call    puts
prompt_reset:
    mov     sp, STACK_TOP
prompt:
    adr     r1, prompt_str
    call    puts
    call    getline
    mov     r4, LINEBUF
    call    skipspace
    ldr     r1, r4
    cmp     r1, 0
    beq     prompt
    or      r1, 0x20            ; lower case
    incnw   r4

    ; find the command: entries are the character, then a branch to its handler
    adr     r2, cmd_table
dispatch_loop:
    ldr     r3, r2
    cmp     r3, 0
    beq     dispatch_unknown
    cmp     r3, r1
    beq     dispatch_found
    addnw   r2, 2
    b       dispatch_loop
dispatch_found:
    jal     r6, r2, 1           ; handlers get r4 = the text after the command
    b       prompt
dispatch_unknown:
    adr     r1, unknown_str
    call    puts
    b       prompt

; bad arguments, from any command
error:
    adr     r1, error_str
    call    puts
    b       prompt_reset

cmd_table:
    .word   0x64                ; d
    b       cmd_dump
    .word   0x6d                ; m
    b       cmd_mem
    .word   0x67                ; g
    b       cmd_go
    .word   0x68                ; h
    b       cmd_help
    .word   0x3f                ; ?
    b       cmd_help
    .word   0

; d addr [count]
cmd_dump:
    push    {r5, lr}
    call    gethex
    cmp     r2, 0
    beq     error
    mov     r5, r1              ; r5 = address
    call    gethex
    cmp     r2, 0
    bne     dump_have_count
    mov     r1, 16
dump_have_count:
    call    endargs
    cmp     r1, 0
    beq     error
    mov     r4, r1              ; r4 = words left
    call    dump_addr
dump_loop:
    mov     r1, 32
    call    putc
    ldr     r1, r5
    call    puthex
    incnw   r5
    dec     r4
    beq     dump_done
    and     r1, r5, 7           ; 8 words a line
    bne     dump_loop
    call    crlf
    call    dump_addr
    b       dump_loop
dump_done:
    call    crlf
    pop     {r5, pc}

; print r5 and a colon
dump_addr:
    push    {lr}
    mov     r1, r5
    call    puthex
    mov     r1, 0x3a
    call    putc
    pop     {pc}

; m addr word...
cmd_mem:
    push    {r5, lr}
    call    gethex
    cmp     r2, 0
    beq     error
    mov     r5, r1
    call    gethex
    cmp     r2, 0
    beq     error
mem_loop:
    str     r1, r5
    incnw   r5
    call    gethex
    cmp     r2, 0
    bne     mem_loop
    call    endargs
    pop     {r5, pc}

; g addr: the callee may change anything, so restart from a fresh stack
cmd_go:
    call    gethex
    cmp     r2, 0
    beq     error
    mov     r5, r1
    call    endargs
    call    r5
    mov     sp, STACK_TOP
    push    {r1}
    adr     r1, go_str
    call    puts
    pop     {r1}
    call    puthex
    call    crlf
    b       prompt_reset

; h, ?
cmd_help:
    push    {lr}
    adr     r1, help_text
    call    puts
    pop     {pc}

; ---- line input and parsing ----

; Read a line into LINEBUF, echoing it; backspace and delete erase. Ends at CR
; or LF, zero terminated; other control characters and overflow are dropped.
getline:
    push    {r4, lr}
    mov     r4, LINEBUF
getline_loop:
    call    getc
    cmp     r1, 13
    beq     getline_done
    cmp     r1, 10
    beq     getline_done
    cmp     r1, 8
    beq     getline_bs
    cmp     r1, 127
    beq     getline_bs
    cmp     r1, 32
    blo     getline_loop
    mov     r2, LINEBUF + LINEMAX
    cmp     r4, r2
    bhs     getline_loop
    str     r1, r4
    incnw   r4
    call    putc
    b       getline_loop
getline_bs:
    mov     r2, LINEBUF
    cmp     r4, r2
    beq     getline_loop
    decnw   r4
    adr     r1, bs_str
    call    puts
    b       getline_loop
getline_done:
    str     r0, r4
    call    crlf
    pop     {r4, pc}

; advance r4 past spaces; uses r3
skipspace:
    ldr     r3, r4
    cmp     r3, 32
    bne     skipspace_done
    incnw   r4
    b       skipspace
skipspace_done:
    ret

; go to error unless only spaces are left at r4; uses r3
endargs:
    ldr     r3, r4
    cmp     r3, 32
    bne     endargs_check
    incnw   r4
    b       endargs
endargs_check:
    cmp     r3, 0
    bne     error
    ret

; Parse a hex number at r4 after any spaces: r1 = value (low 16 bits), r2 =
; digits read, 0 if none. r4 is left after the number. Uses r3.
gethex:
    clr     r1
    clr     r2
gethex_space:
    ldr     r3, r4
    cmp     r3, 32
    bne     gethex_loop
    incnw   r4
    b       gethex_space
gethex_loop:
    ldr     r3, r4
    or      r3, 0x20            ; lower case; digits already have 0x20 set
    sub     r3, 0x30
    blo     gethex_done         ; below '0'
    cmp     r3, 10
    blo     gethex_digit
    sub     r3, 39              ; 'a' becomes 10
    cmp     r3, 10
    blo     gethex_done
    cmp     r3, 16
    bhs     gethex_done
gethex_digit:
    lsl     r1, 4
    or      r1, r3
    incnw   r2
    incnw   r4
    b       gethex_loop
gethex_done:
    ret

; ---- console ----

; send r1[7:0]; uses r2, r3
putc:
    mov     r2, UART
putc_wait:
    ldr     r3, r2, 1
    and     r3, TX_READY
    beq     putc_wait
    str     r1, r2
    ret

; wait for a byte, return it in r1; uses r2
getc:
    mov     r2, UART
getc_wait:
    ldr     r1, r2
    movs    r1, r1              ; N = bit 15, valid
    bpl     getc_wait
    uxtb    r1
    ret

; send the string at r1; uses r1-r3
puts:
    push    {r4, lr}
    mov     r4, r1
puts_loop:
    ldr     r1, r4
    cmp     r1, 0
    beq     puts_done
    call    putc
    incnw   r4
    b       puts_loop
puts_done:
    pop     {r4, pc}

; send r1 as 4 hex digits; uses r1-r3
puthex:
    push    {r4, r5, lr}
    mov     r4, r1
    mov     r5, 4
puthex_loop:
    ror     r4, r4, 12          ; next nibble to the bottom
    and     r1, r4, 15
    cmp     r1, 10
    blo     puthex_digit
    add     r1, 39              ; 10 becomes 'a'
puthex_digit:
    add     r1, 0x30
    call    putc
    dec     r5
    bne     puthex_loop
    pop     {r4, r5, pc}

; send CR LF; uses r1-r3
crlf:
    push    {lr}
    mov     r1, 13
    call    putc
    mov     r1, 10
    call    putc
    pop     {pc}

; ---- strings ----

banner:
    .word   13
    .word   10
    .ascii  "2stage monitor, h for help"
    .word   13
    .word   10
    .word   0
prompt_str:
    .asciiz "> "
bs_str:
    .word   8
    .word   32
    .word   8
    .word   0
error_str:
    .ascii  "bad arguments, h for help"
    .word   13
    .word   10
    .word   0
unknown_str:
    .ascii  "unknown command, h for help"
    .word   13
    .word   10
    .word   0
go_str:
    .asciiz "returned "
help_text:
    .ascii  "d addr [count]   dump count words (default 16)"
    .word   13
    .word   10
    .ascii  "m addr word...   write words from addr"
    .word   13
    .word   10
    .ascii  "g addr           call addr, print the r1 it returns"
    .word   13
    .word   10
    .ascii  "h, ?             this help"
    .word   13
    .word   10
    .word   0
