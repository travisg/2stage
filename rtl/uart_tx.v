`timescale 1ns/1ns

/*
 * 8N1 serial transmitter behind a small FIFO.
 *
 * wr pushes wdata[7:0] when ready is high; ready is low while the FIFO is
 * full. Bytes go out LSB first at BAUD, one bit per DIV clocks. tx idles
 * high from configuration.
 */
module uart_tx #(
    parameter CLK_HZ = 50_000_000,
    parameter BAUD = 115_200,
    parameter FIFO_AWIDTH = 4
) (
    input clk,
    input rst,

    input wr,
    input [7:0] wdata,
    output ready,

    output logic tx = 1
);

localparam DIV = (CLK_HZ + BAUD / 2) / BAUD;
localparam A = FIFO_AWIDTH;

/* pointers carry one extra bit to tell full from empty */
logic [7:0] fifo [2**A];
logic [A:0] wptr = '0;
logic [A:0] rptr = '0;
wire empty = wptr == rptr;
wire full = (wptr[A] != rptr[A]) && (wptr[A-1:0] == rptr[A-1:0]);
assign ready = !full;

/* shift holds the data bits not yet sent, then the stop bit; nbits counts
 * the frame's bits still to finish, including the one on tx */
logic [8:0] shift = '1;
logic [3:0] nbits = '0;
logic [$clog2(DIV)-1:0] baud = '0;

always_ff @(posedge clk) begin
    if (rst) begin
        wptr <= '0;
        rptr <= '0;
        nbits <= '0;
        tx <= 1;
    end else begin
        if (wr && !full) begin
            fifo[wptr[A-1:0]] <= wdata;
            wptr <= wptr + 1'b1;
        end

        if (nbits == 0) begin
            if (!empty) begin
                tx <= 0; /* start bit */
                shift <= { 1'b1, fifo[rptr[A-1:0]] };
                rptr <= rptr + 1'b1;
                nbits <= 4'd10;
                baud <= DIV[$clog2(DIV)-1:0] - 1'b1;
            end
        end else if (baud != 0) begin
            baud <= baud - 1'b1;
        end else begin
            baud <= DIV[$clog2(DIV)-1:0] - 1'b1;
            nbits <= nbits - 1'b1;
            if (nbits != 1) begin
                tx <= shift[0];
                shift <= { 1'b1, shift[8:1] };
            end
        end
    end
end

endmodule // uart_tx
