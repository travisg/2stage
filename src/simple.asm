start:
    // Basic ALU tests
    mov     r1, 10
    mov     r2, 20
    add     r3, r1, r2      // r3 should be 30
    
    // Test branch short offset
    cmp     r3, 30
    beq     equal
    b       end

equal:
    // memory test
    mov     r4, 0x100
    str     r3, r4
    ldr     r5, r4          // r5 should be 30

end:
    b       end             // Halt
