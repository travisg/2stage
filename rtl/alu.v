/*
 * Copyright (c) 2014 Travis Geiselbrecht
 *
 * Permission is hereby granted, free of charge, to any person obtaining
 * a copy of this software and associated documentation files
 * (the "Software"), to deal in the Software without restriction,
 * including without limitation the rights to use, copy, modify, merge,
 * publish, distribute, sublicense, and/or sell copies of the Software,
 * and to permit persons to whom the Software is furnished to do so,
 * subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be
 * included in all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 * EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
 * MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
 * IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
 * CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
 * TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
 * SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
 */
`timescale 1ns/1ns

/*
 * ALU for the alu-format ops. op is the low 4 bits of the 5 bit opcode; the
 * load/store entries only compute the address (a + b) and leave the flags alone.
 *
 * Flags follow the ARM convention: C after sub/sbc is 1 when no borrow occurred
 * (sub is a + ~b + 1, sbc is a + ~b + C), shifts move the last bit shifted out into
 * C and leave V untouched, and a shift by 0 preserves C.
 */
module alu(
    input [3:0] op,

    input [WIDTH-1:0] a,
    input [WIDTH-1:0] b,
    output logic [WIDTH-1:0] result,

    input [3:0] cc_in,
    output logic [3:0] cc_out
);

parameter WIDTH = 16;

localparam OP_ADDNW = 4'b0000;
localparam OP_ADD   = 4'b0001;
localparam OP_ADC   = 4'b0010;
localparam OP_SUB   = 4'b0011;
localparam OP_SBC   = 4'b0100;
localparam OP_AND   = 4'b0101;
localparam OP_OR    = 4'b0110;
localparam OP_XOR   = 4'b0111;
localparam OP_LSL   = 4'b1000;
localparam OP_LSR   = 4'b1001;
localparam OP_ASR   = 4'b1010;
localparam OP_ROR   = 4'b1011;
localparam OP_LDR   = 4'b1100;
localparam OP_STR   = 4'b1101;

/* cc is { N, Z, C, V } */
wire c_in = cc_in[1];

/* adder shared by add/adc/sub/sbc/addnw/ldr/str: a + b_eff + cin_eff */
wire is_sub = (op == OP_SUB) || (op == OP_SBC);
wire [WIDTH-1:0] b_eff = is_sub ? ~b : b;
logic cin_eff;
always_comb begin
    case (op)
        OP_ADC:  cin_eff = c_in;
        OP_SUB:  cin_eff = 1'b1;
        OP_SBC:  cin_eff = c_in;
        default: cin_eff = 1'b0;
    endcase
end
wire [WIDTH:0] sum = {1'b0, a} + {1'b0, b_eff} + {{WIDTH{1'b0}}, cin_eff};
wire sum_c = sum[WIDTH];
wire sum_v = (a[WIDTH-1] == b_eff[WIDTH-1]) && (sum[WIDTH-1] != a[WIDTH-1]);

/* shifter: amounts >= WIDTH saturate, ror is modulo WIDTH */
wire [3:0] sh = b[3:0];
wire sh_ge16 = |b[WIDTH-1:4];
wire sh_zero = (b == 0);
wire [3:0] sh_m1 = sh - 4'd1;         /* index of the last bit shifted out, right shifts */
wire [3:0] sh_l = 4'd0 - sh;          /* WIDTH - sh, left shifts (sh != 0) */

typedef enum logic [1:0] {
    CC_WB_NONE,
    CC_WB_NZCV,
    CC_WB_NZ,
    CC_WB_NZC
} cc_wb_type;
cc_wb_type cc_wb;

logic c_out;

always_comb begin
    cc_wb = CC_WB_NONE;
    c_out = c_in;
    result = 16'bX;

    case (op)
        OP_ADDNW, OP_LDR, OP_STR: begin
            result = sum[WIDTH-1:0];
        end
        OP_ADD, OP_ADC, OP_SUB, OP_SBC: begin
            cc_wb = CC_WB_NZCV;
            result = sum[WIDTH-1:0];
            c_out = sum_c;
        end
        OP_AND: begin
            cc_wb = CC_WB_NZ;
            result = a & b;
        end
        OP_OR: begin
            cc_wb = CC_WB_NZ;
            result = a | b;
        end
        OP_XOR: begin
            cc_wb = CC_WB_NZ;
            result = a ^ b;
        end
        OP_LSL: begin
            cc_wb = CC_WB_NZC;
            if (sh_zero) begin
                result = a;
            end else if (!sh_ge16) begin
                result = a << sh;
                c_out = a[sh_l];
            end else begin
                result = 0;
                c_out = (b == 16) ? a[0] : 1'b0;
            end
        end
        OP_LSR: begin
            cc_wb = CC_WB_NZC;
            if (sh_zero) begin
                result = a;
            end else if (!sh_ge16) begin
                result = a >> sh;
                c_out = a[sh_m1];
            end else begin
                result = 0;
                c_out = (b == 16) ? a[WIDTH-1] : 1'b0;
            end
        end
        OP_ASR: begin
            cc_wb = CC_WB_NZC;
            if (sh_zero) begin
                result = a;
            end else if (!sh_ge16) begin
                result = $signed(a) >>> sh;
                c_out = a[sh_m1];
            end else begin
                result = {WIDTH{a[WIDTH-1]}};
                c_out = a[WIDTH-1];
            end
        end
        OP_ROR: begin
            cc_wb = CC_WB_NZC;
            if (sh == 0) begin
                result = a;
            end else begin
                result = (a >> sh) | (a << sh_l);
                c_out = a[sh_m1];
            end
        end
        default: ;
    endcase

    /* set conditions depending on op class */
    cc_out = cc_in;
    if (cc_wb != CC_WB_NONE) begin
        cc_out[3] = result[WIDTH-1];
        cc_out[2] = (result == 0);
    end
    if (cc_wb == CC_WB_NZCV || cc_wb == CC_WB_NZC) begin
        cc_out[1] = c_out;
    end
    if (cc_wb == CC_WB_NZCV) begin
        cc_out[0] = sum_v;
    end
end

endmodule
