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

module dpi_memory (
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
parameter INSTANCE = 0;

import "DPI-C" function void dpi_mem_write(input integer i, input integer addr, input integer data, input integer be);
import "DPI-C" function void dpi_mem_read(input integer i, input integer addr, output integer data);

/* The DPI read lands in a temporary and is registered with a nonblocking
 * assignment so rdata has the same one-cycle latency as memory.v; assigning
 * the output argument straight to rdata is a blocking write that can be
 * observed by the cpu in the same edge. */
integer rdata_tmp;

always_ff @(posedge clk) begin
    if (we) begin
        dpi_mem_write(INSTANCE, { 16'b0, waddr }, { 16'b0, wdata }, { 30'b0, be });
    end

    if (re) begin
        dpi_mem_read(INSTANCE, { 16'b0, raddr }, rdata_tmp);
        rdata <= rdata_tmp[DWIDTH-1:0];
    end
end



endmodule
