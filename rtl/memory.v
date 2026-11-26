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

module memory (
    input clk,
    input rst,

    input re,
    input [AWIDTH-1:0] raddr,
    output reg [DWIDTH-1:0] rdata,

    input we,
    input [1:0] be,
    input [AWIDTH-1:0] waddr,
    input [DWIDTH-1:0] wdata
);
parameter AWIDTH = 16;
parameter DWIDTH = 16;
parameter MEMH_FILE = "";

/* Quartus infers byte-enabled block RAM only from packed byte lanes, and
 * Vivado only from bit slices of a flat word; each builds the other's
 * coding as flops. */
`ifdef ALTERA_RESERVED_QIS
logic [1:0][7:0] mem [2**AWIDTH-1:0];
`else
reg [DWIDTH-1:0] mem [2**AWIDTH-1:0];
`endif

//initial begin
//    for (int i = 0; i < 2**AWIDTH-1; i++)
//        mem[i] = 0;
//end

initial begin
    if (MEMH_FILE != "")
        $readmemh(MEMH_FILE, mem);
end

/* zero out or register the read */
always_ff @(posedge clk) begin
    if (we) begin
`ifdef ALTERA_RESERVED_QIS
        if (be[0]) mem[waddr][0] <= wdata[7:0];
        if (be[1]) mem[waddr][1] <= wdata[15:8];
`else
        if (be[0]) mem[waddr][7:0] <= wdata[7:0];
        if (be[1]) mem[waddr][15:8] <= wdata[15:8];
`endif
    end

    if (re) begin
        rdata <= mem[raddr];
    end
end



endmodule
