`timescale 1ns/1ns

/*
 * Top level for the Digilent Nexys A7-100T.
 *
 * The cpu runs at 50 MHz, from an MMCM on the 100 MHz board clock; through
 * block RAM its critical path is ~12 ns. It has 32K words of RAM loaded at
 * configuration from src/test.hex, and addresses 0x8000 and up alias it.
 * sw[0] steps the cpu at ~6 Hz instead. cpu_resetn (active low) resets it.
 *
 * Display: digits 7-4 show the bus address, digits 3-0 the read data.
 * led[15:0] hold the last word stored. rgb1 shows re (blue) and we (green).
 */
module top(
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
    output logic rgb2_red_o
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

/* MEMH_FILE is relative to the synthesis run dir, nexsys-a7.runs/synth_1.
 * 32K words is one RAMB36 per bit; 64K cascades pairs, which fails DRC
 * REQP-1962 (ADDR15 tie mismatch) in Vivado 2025.1. */
memory #(.AWIDTH(15), .MEMH_FILE("../../../../src/test.hex"))
mem(
    .clk(cpu_clk),
    .rst(rst),

    .raddr(cpu_addr[14:0]),
    .rdata(cpu_rdata),
    .re(cpu_re),

    .waddr(cpu_addr[14:0]),
    .wdata(cpu_wdata),
    .we(cpu_we),
    .be(cpu_be)
);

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
