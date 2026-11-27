`timescale 1ns/1ns

/*
 * Top level for the Digilent Nexys A7-100T.
 *
 * The cpu runs at 50 MHz, from an MMCM on the 100 MHz board clock; through
 * block RAM its critical path is ~12 ns. It has 32K words of RAM loaded at
 * configuration from MEMH_FILE (src/test.hex by default), and addresses
 * 0x8000-0xefff alias it. sw[0] steps the cpu at ~6 Hz instead. cpu_resetn
 * (active low) resets it.
 *
 * I/O, 0xf000-0xffff, is the USB-UART at 115200 8N1:
 *   0xf000 write: send the low byte
 *   0xf000 read:  bit 15 = a received byte was waiting, 7:0 = that byte; the
 *                 read removes it
 *   0xf001 read:  bit 0 = the transmit FIFO has room, bit 1 = a byte waits
 * Other I/O addresses read 0 and ignore writes.
 *
 * Display: digits 7-4 show the bus address, digits 3-0 the read data.
 * led[15:0] hold the last word stored. rgb1 shows re (blue) and we (green).
 */
module top #(
    /* relative to the synthesis run dir, nexsys-a7.runs/synth_1 */
    parameter MEMH_FILE = "../../../../src/test.hex"
) (
    input clk_i,
    input rstn_i,

    input [15:0] sw_i,

    input btnc_i,
    input btnu_i,
    input btnl_i,
    input btnr_i,
    input btnd_i,

    output logic [15:0] led_o,
    output logic [7:0] disp_seg_o,
    output logic [7:0] disp_an_o,

    output logic rgb1_blue_o,
    output logic rgb1_green_o,
    output logic rgb1_red_o,
    output logic rgb2_blue_o,
    output logic rgb2_green_o,
    output logic rgb2_red_o,

    output uart_tx_o,
    input uart_rx_i
);

/* 50 MHz: VCO 100 MHz * 10 = 1 GHz, / 20 */
wire clk_unbuf;
wire clk;
wire locked;
`ifdef VERILATOR
assign clk_unbuf = clk_i;
assign clk = clk_i;
assign locked = 1;
`else
wire clkfb;
MMCME2_BASE #(
    .CLKIN1_PERIOD(10.0),
    .CLKFBOUT_MULT_F(10.0),
    .CLKOUT0_DIVIDE_F(20.0)
) mmcm(
    .CLKIN1(clk_i),
    .CLKFBIN(clkfb),
    .CLKFBOUT(clkfb),
    .CLKOUT0(clk_unbuf),
    .LOCKED(locked),
    .RST(1'b0),
    .PWRDWN(1'b0)
);
BUFG clk_bufg(.I(clk_unbuf), .O(clk));
`endif

/* free running divider: display refresh and the slow step tick */
logic [22:0] div = '0;
always_ff @(posedge clk)
    div <= div + 1'b1;

/* cpu clock: clk, or one pulse per div wrap when sw[0] is on */
logic slow_sw = 0;
logic cpu_ce = 0;
always_ff @(posedge clk) begin
    slow_sw <= sw_i[0];
    cpu_ce <= !slow_sw || (div == '1);
end

wire cpu_clk;
`ifdef VERILATOR
logic ce_latch;
always_latch if (!clk_unbuf) ce_latch = cpu_ce;
assign cpu_clk = clk_unbuf & ce_latch;
`else
BUFGCE cpu_bufg(.I(clk_unbuf), .CE(cpu_ce), .O(cpu_clk));
`endif

/* reset: synchronized to the cpu clock, held for 16 cpu clocks after the
 * MMCM locks and after cpu_resetn is released */
logic [1:0] rstn_sync = '0;
logic [3:0] rst_count = '0;
logic rst = 1;
always_ff @(posedge cpu_clk) begin
    rstn_sync <= { rstn_sync[0], rstn_i & locked };
    if (!rstn_sync[1]) begin
        rst_count <= '0;
        rst <= 1;
    end else if (rst_count != '1) begin
        rst_count <= rst_count + 1'b1;
        rst <= 1;
    end else begin
        rst <= 0;
    end
end

/* cpu and memory, wired as in testbench.v */
wire [15:0] cpu_addr;
wire [15:0] cpu_wdata;
wire [15:0] cpu_rdata;
wire cpu_re;
wire cpu_we;
wire [1:0] cpu_be;

cpu cpu0(
    .clk(cpu_clk),
    .rst(rst),

    .addr(cpu_addr),
    .rdata(cpu_rdata),
    .wdata(cpu_wdata),
    .re(cpu_re),
    .we(cpu_we),
    .be(cpu_be)
);

/* bus decode: 0xf000 and up is I/O, everything else RAM */
wire io_sel = cpu_addr[15:12] == 4'hf;

/* 32K words is one RAMB36 per bit; 64K cascades pairs, which fails DRC
 * REQP-1962 (ADDR15 tie mismatch) in Vivado 2025.1. */
wire [15:0] mem_rdata;
memory #(.AWIDTH(15), .MEMH_FILE(MEMH_FILE))
mem(
    .clk(cpu_clk),
    .rst(rst),

    .raddr(cpu_addr[14:0]),
    .rdata(mem_rdata),
    .re(cpu_re),

    .waddr(cpu_addr[14:0]),
    .wdata(cpu_wdata),
    .we(cpu_we && !io_sel),
    .be(cpu_be)
);

/* The UART runs on clk so its baud rate doesn't depend on sw[0]. cpu_ce high
 * at a clk edge means cpu_clk has an edge there too, so it qualifies the
 * store to one push per cpu bus cycle. */
wire uart_ready;
uart_tx #(.CLK_HZ(50_000_000), .BAUD(115_200))
uart_tx0(
    .clk(clk),
    .rst(rst),

    .wr(cpu_ce && cpu_we && cpu_addr == 16'hf000),
    .wdata(cpu_wdata[7:0]),
    .ready(uart_ready),

    .tx(uart_tx_o)
);

/* re is also high during a store (the fetcher keeps it up), so a read
 * needs !we. */
wire io_read = cpu_re && !cpu_we;

/* The cpu takes the head byte when its read of 0xf000 captures valid. rx_take
 * toggles on that same cpu_clk edge and the clk side pops when it sees the
 * toggle, so the pop follows exactly what the cpu captured, whichever way
 * the two clocks' edges are ordered. The pop lands a clk or two later; a
 * load takes three cpu cycles, so the next read sees the new head. */
wire [7:0] rx_data;
wire rx_valid;
logic rx_take = 0;
logic rx_seen = 0;
always_ff @(posedge cpu_clk)
    if (io_read && cpu_addr == 16'hf000 && rx_valid)
        rx_take <= !rx_take;
always_ff @(posedge clk)
    rx_seen <= rx_take;

uart_rx #(.CLK_HZ(50_000_000), .BAUD(115_200))
uart_rx0(
    .clk(clk),
    .rst(rst),

    .rx(uart_rx_i),

    .rd(rx_take != rx_seen),
    .rdata(rx_data),
    .valid(rx_valid)
);

/* I/O read data has the same one cycle latency as the RAM; like the RAM's
 * rdata, the select holds while re is low */
logic io_rd = 0;
logic [15:0] io_rdata = '0;
always_ff @(posedge cpu_clk) begin
    if (cpu_re) begin
        io_rd <= io_sel;
        case (cpu_addr)
        16'hf000: io_rdata <= { rx_valid, 7'b0, rx_valid ? rx_data : 8'h0 };
        16'hf001: io_rdata <= { 14'b0, rx_valid, uart_ready };
        default:  io_rdata <= 16'h0;
        endcase
    end
end

assign cpu_rdata = io_rd ? io_rdata : mem_rdata;

logic [15:0] last_store = '0;
always_ff @(posedge cpu_clk) begin
    if (cpu_we) begin
        if (cpu_be[0]) last_store[7:0] <= cpu_wdata[7:0];
        if (cpu_be[1]) last_store[15:8] <= cpu_wdata[15:8];
    end
end

assign led_o = last_store;

assign rgb1_blue_o = cpu_re;
assign rgb1_green_o = cpu_we;
assign rgb1_red_o = 0;
assign rgb2_blue_o = 0;
assign rgb2_green_o = 0;
assign rgb2_red_o = 0;

/* 7 segment display: scan one digit per 2^16 clocks (~760 Hz) */
logic [31:0] disp_value;
logic [2:0] digit = '0;
always_ff @(posedge clk) begin
    disp_value <= { cpu_addr, cpu_rdata };
    if (div[15:0] == '1)
        digit <= digit + 1'b1;
end

wire [6:0] seg;
seven_segment digit_decode(
    .in(disp_value[4*digit +: 4]),
    .led(seg)
);

/* anodes and segments are active low; digit 0 is the rightmost */
always_ff @(posedge clk) begin
    disp_an_o <= ~(8'b1 << digit);
    disp_seg_o <= { 1'b1, seg };
end

endmodule // top

/* hex digit to active low segments g..a */
module seven_segment(
    input [3:0] in,
    output logic [6:0] led
);
    always_comb begin
        case (in)
            0: led = 7'b1000000;
            1: led = 7'b1111001;
            2: led = 7'b0100100;
            3: led = 7'b0110000;
            4: led = 7'b0011001;
            5: led = 7'b0010010;
            6: led = 7'b0000010;
            7: led = 7'b1111000;
            8: led = 7'b0000000;
            9: led = 7'b0011000;
            10: led = 7'b0001000;
            11: led = 7'b0000011;
            12: led = 7'b1000110;
            13: led = 7'b0100001;
            14: led = 7'b0000110;
            15: led = 7'b0001110;
        endcase
    end
endmodule // seven_segment
