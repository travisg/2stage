/*
 * Standalone check of alu.v against a reference model of the isa.txt flag
 * semantics (the same rules the Rust emulator implements). Every op is run
 * over a grid of operands and incoming flags; any mismatch is reported.
 */

#include <cstdio>
#include <cstdint>
#include <vector>

#include "Valu.h"
#include "verilated.h"

enum {
    OP_ADDNW, OP_ADD, OP_ADC, OP_SUB, OP_SBC, OP_AND, OP_OR, OP_XOR,
    OP_LSL, OP_LSR, OP_ASR, OP_ROR, OP_LDR, OP_STR, OP_COUNT
};

static const char *op_names[OP_COUNT] = {
    "addnw", "add", "adc", "sub", "sbc", "and", "or", "xor",
    "lsl", "lsr", "asr", "ror", "ldr", "str",
};

/* cc is { N, Z, C, V } */
static const int N = 8, Z = 4, C = 2, V = 1;

static int ref(int op, uint16_t a, uint16_t b, int cc_in, uint16_t *result) {
    int cc = cc_in;
    bool n = cc & N, z = cc & Z, c = cc & C, v = cc & V;
    uint16_t d = 0;
    bool wb_nz = false, wb_c = false, wb_v = false;

    switch (op) {
    case OP_ADDNW: case OP_LDR: case OP_STR:
        d = a + b;
        break;
    case OP_ADD: case OP_ADC: {
        uint32_t cin = (op == OP_ADC && c) ? 1 : 0;
        uint32_t r = (uint32_t)a + b + cin;
        d = r;
        c = r > 0xffff;
        v = !((a ^ b) & 0x8000) && ((a ^ d) & 0x8000);
        wb_nz = wb_c = wb_v = true;
        break;
    }
    case OP_SUB: case OP_SBC: {
        uint32_t borrow = (op == OP_SBC && !c) ? 1 : 0;
        uint32_t r = (uint32_t)a - b - borrow;
        d = r;
        c = (uint32_t)a >= (uint32_t)b + borrow;
        v = ((a ^ b) & 0x8000) && ((a ^ d) & 0x8000);
        wb_nz = wb_c = wb_v = true;
        break;
    }
    case OP_AND: d = a & b; wb_nz = true; break;
    case OP_OR:  d = a | b; wb_nz = true; break;
    case OP_XOR: d = a ^ b; wb_nz = true; break;
    case OP_LSL:
        wb_nz = wb_c = true;
        if (b == 0) d = a;
        else if (b < 16) { d = a << b; c = a & (1 << (16 - b)); }
        else if (b == 16) { d = 0; c = a & 1; }
        else { d = 0; c = false; }
        break;
    case OP_LSR:
        wb_nz = wb_c = true;
        if (b == 0) d = a;
        else if (b < 16) { d = a >> b; c = a & (1 << (b - 1)); }
        else if (b == 16) { d = 0; c = a & 0x8000; }
        else { d = 0; c = false; }
        break;
    case OP_ASR:
        wb_nz = wb_c = true;
        if (b == 0) d = a;
        else if (b < 16) { d = (int16_t)a >> b; c = a & (1 << (b - 1)); }
        else { d = (int16_t)a >> 15; c = d & 1; }
        break;
    case OP_ROR: {
        wb_nz = wb_c = true;
        int sh = b & 15;
        if (sh == 0) d = a;
        else { d = (a >> sh) | (a << (16 - sh)); c = a & (1 << (sh - 1)); }
        break;
    }
    }

    if (wb_nz) { n = d & 0x8000; z = d == 0; }
    if (wb_c) cc = (cc & ~C) | (c ? C : 0);
    if (wb_v) cc = (cc & ~V) | (v ? V : 0);
    if (wb_nz) cc = (cc & ~(N | Z)) | (n ? N : 0) | (z ? Z : 0);

    *result = d;
    return cc;
}

int main(int argc, char **argv) {
    Verilated::commandArgs(argc, argv);
    Valu *alu = new Valu;

    std::vector<uint16_t> vals = {
        0x0000, 0x0001, 0x0002, 0x000f, 0x0010, 0x0011, 0x00ff, 0x0100,
        0x1234, 0x7fff, 0x8000, 0x8001, 0xabcd, 0xfff0, 0xfffe, 0xffff,
    };
    std::vector<uint16_t> shifts;
    for (int i = 0; i <= 18; i++) shifts.push_back(i);
    shifts.push_back(0x20);
    shifts.push_back(0x8000);
    shifts.push_back(0xffff);

    long checked = 0, failed = 0;
    for (int op = 0; op < OP_COUNT; op++) {
        bool is_shift = op >= OP_LSL && op <= OP_ROR;
        const std::vector<uint16_t> &bs = is_shift ? shifts : vals;
        for (uint16_t a : vals) {
            for (uint16_t b : bs) {
                for (int cc = 0; cc < 16; cc++) {
                    alu->op = op;
                    alu->a = a;
                    alu->b = b;
                    alu->cc_in = cc;
                    alu->eval();

                    uint16_t want;
                    int want_cc = ref(op, a, b, cc, &want);
                    checked++;
                    if (alu->result != want || alu->cc_out != want_cc) {
                        failed++;
                        if (failed <= 40) {
                            printf("FAIL %-5s a=%04x b=%04x cc_in=%x: got %04x cc=%x, want %04x cc=%x\n",
                                   op_names[op], a, b, cc, alu->result, alu->cc_out, want, want_cc);
                        }
                    }
                }
            }
        }
    }

    printf("alu_test: %ld checked, %ld failed\n", checked, failed);
    alu->final();
    delete alu;
    return failed ? 1 : 0;
}
