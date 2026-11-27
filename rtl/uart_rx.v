`timescale 1ns/1ns

/*
 * 8N1 serial receiver into a small FIFO.
 *
 * rdata is the oldest byte and valid says there is one; rd drops it. rx is
 * synchronized here. Each bit is sampled once, at its middle as timed from the
 * start bit's falling edge. A frame whose stop bit is low is dropped, and the
 * receiver waits for the line to go high before looking for the next start
 * bit. A byte that arrives while the FIFO is full is dropped.
 */
module uart_rx #(
    parameter CLK_HZ = 50_000_000,
    parameter BAUD = 115_200,
    parameter FIFO_AWIDTH = 4
) (
    input clk,
    input rst,

    input rx,

    input rd,
    output [7:0] rdata,
    output valid
);

localparam DIV = (CLK_HZ + BAUD / 2) / BAUD;
localparam W = $clog2(DIV);
localparam A = FIFO_AWIDTH;

logic [7:0] fifo [2**A];
logic [A:0] wptr = '0;
logic [A:0] rptr = '0;
wire empty = wptr == rptr;
wire full = (wptr[A] != rptr[A]) && (wptr[A-1:0] == rptr[A-1:0]);
assign rdata = fifo[rptr[A-1:0]];
assign valid = !empty;

logic [1:0] sync = '1;
wire rxs = sync[1];

localparam IDLE = 3'd0, START = 3'd1, DATA = 3'd2, STOP = 3'd3, BREAK = 3'd4;
logic [2:0] state = IDLE;
logic [W-1:0] baud = '0;
logic [2:0] bitn = '0;
logic [7:0] shift = '0;

always_ff @(posedge clk) begin
    sync <= { sync[0], rx };

    if (rst) begin
        wptr <= '0;
        rptr <= '0;
        state <= IDLE;
    end else begin
        if (rd && !empty)
            rptr <= rptr + 1'b1;

        case (state)
        IDLE: begin
            if (!rxs) begin
                state <= START;
                baud <= W'(DIV / 2 - 1);
            end
        end
        START: begin
            /* mid start bit: still low, or it was a glitch */
            if (baud != 0)
                baud <= baud - 1'b1;
            else if (rxs)
                state <= IDLE;
            else begin
                state <= DATA;
                baud <= W'(DIV - 1);
                bitn <= '0;
            end
        end
        DATA: begin
            if (baud != 0)
                baud <= baud - 1'b1;
            else begin
                shift <= { rxs, shift[7:1] };
                baud <= W'(DIV - 1);
                bitn <= bitn + 1'b1;
                if (bitn == 3'd7)
                    state <= STOP;
            end
        end
        STOP: begin
            /* back to IDLE at mid stop bit, so a sender running slightly fast
             * can start its next frame without slipping */
            if (baud != 0)
                baud <= baud - 1'b1;
            else if (rxs) begin
                if (!full) begin
                    fifo[wptr[A-1:0]] <= shift;
                    wptr <= wptr + 1'b1;
                end
                state <= IDLE;
            end else
                state <= BREAK;
        end
        BREAK: begin
            if (rxs)
                state <= IDLE;
        end
        default: state <= IDLE;
        endcase
    end
end

endmodule // uart_rx
