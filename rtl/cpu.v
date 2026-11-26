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
 * Two stage cpu: stage 1 fetches, stage 2 decodes and executes, taking extra
 * cycles through a small state machine for two-word instructions, memory
 * access, taken branches and push/pop transfer lists.
 *
 * Programmer's model (isa.txt): r0 reads as zero, r7 is the stack pointer used
 * by push/pop, r6 is the link register written by jal #simm11. pc and cr are
 * the special registers reachable through the 110is b mode; pc is only written
 * by b<cond>, jal and pop, and cr as a destination is only written by addnw.
 */
module cpu(
    input clk,
    input rst,

    output [IADDRWIDTH-1:0] addr,
    input  [DWIDTH-1:0] rdata,
    output logic [DWIDTH-1:0] wdata,
    output re,
    output we,
    output logic [1:0] be
);

localparam IADDRWIDTH = 16;
localparam DWIDTH = 16;

/* shared address bus */
logic ifetch_active;
logic load_active;
logic store_active;
logic [IADDRWIDTH-1:0] ifetch_address;
logic [IADDRWIDTH-1:0] load_store_address;
assign addr = (load_active || store_active) ? load_store_address :
                ifetch_active ? ifetch_address : 16'dX;
wire ifetch_bus_cycle = ifetch_active && !(load_active || store_active);

assign re = ifetch_active || load_active;
assign we = store_active;

/* first stage (instruction fetch) */
reg [IADDRWIDTH-1:0] pc;
logic [IADDRWIDTH-1:0] s1_ifetch;
logic [IADDRWIDTH-1:0] pc_next;
logic s1_ifetch_valid;
logic s2_to_s1_take_branch;
logic s2_to_s1_stall;
logic [IADDRWIDTH-1:0] s2_pc_next;

assign ifetch_address = pc_next;

always_comb begin
    if (rst) begin
        pc_next = 16'hffff;
        ifetch_active = 0;
    end else if (s2_to_s1_stall) begin
        pc_next = pc;
        ifetch_active = 1;
    end else begin
        pc_next = s2_to_s1_take_branch ? s2_pc_next : pc + 16'd1; /* default to next instruction */
        ifetch_active = 1;
    end
    s1_ifetch = rdata; /* default to whatever is coming back on the instruction bus */
end

always_ff @(posedge clk) begin
    pc <= pc_next;
    /* should there be valid data in s1_ifetch? */
    s1_ifetch_valid <= ifetch_bus_cycle;
end

/* second stage */
reg [IADDRWIDTH-1:0] ir = 0;
reg [15:0] mem_immediate;
logic [15:0] mem_immediate_next;

/* While stage 2 holds an instruction, pc is the address of the word after it,
 * which is what pc reads as when used as an operand. */

/* control register: NZCV in [15:12], control byte in [7:0] */
reg [15:0] reg_cr;
logic [15:0] reg_cr_next;

wire reg_cc_n = reg_cr[15];
wire reg_cc_z = reg_cr[14];
wire reg_cc_c = reg_cr[13];
wire reg_cc_v = reg_cr[12];

/* push/pop transfer state: the remaining list (r0..r7, cr, pc as bits 0-9),
 * the running address, the popped pc, and whether r7 gets the final address */
reg [9:0] xfer_list;
reg [15:0] xfer_addr;
reg [15:0] xfer_pc;
reg xfer_sp_wb;
reg xfer_pc_wb;
logic [9:0] xfer_list_next;
logic [15:0] xfer_addr_next;
logic [15:0] xfer_pc_next;
logic xfer_sp_wb_next;
logic xfer_pc_wb_next;

/* decoder */
wire [4:0] op = ir[15:11];
wire [3:0] alu_op_field = ir[14:11];
wire [2:0] reg_d = ir[10:8];
wire [2:0] reg_a = ir[7:5];
wire [2:0] reg_b = ir[2:0];

    /* op classes */
wire is_alu = (op[4:3] == 2'b00) || (op[4:2] == 3'b010);   /* 00000 - 01011 */
wire is_shift = (op[4:2] == 3'b010);                        /* 01000 - 01011 */
wire is_jal = (op == 5'b01100);
wire is_jal_short = (op == 5'b01101);
wire is_pop = (op == 5'b01110);
wire is_push = (op == 5'b01111);
wire is_branch = (op[4:3] == 2'b10);
wire is_mem = (op[4:3] == 2'b11) && (op[2:1] != 2'b11);      /* 11000 - 11101 */
wire mem_byte = op[2];                                      /* 1110L: L in bit 0 */
wire mem_store = mem_byte ? op[0] : op[1];                  /* 110LM: L in bit 1 */
wire mem_special_base = is_mem && !mem_byte && op[0];       /* [sp|pc + #imm7] */
wire is_alu_format = is_alu || is_jal || (is_mem && !mem_special_base);

    /* b field modes for alu format ops */
wire b_is_imm4 = !ir[4];
wire b_is_reg = (ir[4:3] == 2'b10) && (reg_b != 3'd0);
wire b_is_imm16 = (ir[4:0] == 5'b10000);
wire b_is_special = (ir[4:2] == 3'b110);
wire b_special_i = ir[1];
wire b_special_s = ir[0];
wire a_special = b_is_special && !b_special_s;
wire d_special = b_is_special && b_special_s;
wire needs_imm16 = is_alu_format && (b_is_imm16 || (b_is_special && b_special_i));
wire [15:0] imm4 = is_shift ? { 12'b0, ir[3:0] } : { {12{ir[3]}}, ir[3:0] };

    /* branches: 10 CCCC oooooooooo, and crset/crclr in the nv block */
wire [3:0] branch_cc = ir[13:10];
wire [15:0] branch_offset = { {6{ir[9]}}, ir[9:0] };
wire is_cr_mask = is_branch && (branch_cc == 4'b1111) && !ir[9];
wire cr_mask_set = ir[8];
wire [7:0] cr_mask = ir[7:0];

    /* jal #simm11 */
wire [15:0] jal_short_offset = { {5{ir[10]}}, ir[10:0] };

logic [15:0] reg_a_out;
logic [15:0] reg_b_out;
logic [15:0] reg_c_out;
logic [2:0] raddr_a;
logic [2:0] raddr_c;
logic [3:0] alu_op;
logic [15:0] alu_a_in;
logic [15:0] alu_b_in;
logic [15:0] alu_result;
logic [3:0] alu_cc;
logic do_reg_writeback;
logic [2:0] writeback_addr;
logic [15:0] writeback_result;

typedef enum logic [3:0] {
    DECODE,
    IR_IMMEDIATE,
    LS1,
    LS2,
    BRANCH_DELAY,
    XFER_PUSH,
    XFER_POP_ADDR,
    XFER_POP_DATA,
    XFER_END1,
    XFER_END2
} state_t;
state_t state = DECODE;
state_t state_next;

wire xfer_active = (state == XFER_PUSH) || (state == XFER_POP_ADDR) || (state == XFER_POP_DATA);

/* push stores from the highest register down, pop loads from the lowest up */
function automatic [3:0] highest_set(input [9:0] l);
    highest_set = 4'd0;
    for (int i = 0; i < 10; i++)
        if (l[i]) highest_set = i[3:0];
endfunction

function automatic [3:0] lowest_set(input [9:0] l);
    lowest_set = 4'd0;
    for (int i = 9; i >= 0; i--)
        if (l[i]) lowest_set = i[3:0];
endfunction

wire [3:0] xfer_k = (state == XFER_PUSH) ? highest_set(xfer_list) : lowest_set(xfer_list);
wire [9:0] xfer_list_less_k = xfer_list & ~(10'd1 << xfer_k);

/* operand selection: depends only on the instruction and register state, so the
 * alu result can feed the state machine below without a combinational loop */
always_comb begin
    raddr_a = mem_special_base ? 3'd7 : reg_a;
    raddr_c = xfer_active ? xfer_k[2:0] : ((is_push || is_pop) ? 3'd7 : reg_d);

    alu_op = is_alu ? alu_op_field : 4'b0000;

    if (mem_special_base) begin
        alu_a_in = ir[7] ? pc : reg_a_out;
        alu_b_in = { 9'b0, ir[6:0] };
    end else begin
        if (a_special) begin
            case (reg_a)
                3'd0: alu_a_in = pc;
                3'd3: alu_a_in = reg_cr;
                default: alu_a_in = 16'd0; /* unimplemented special register */
            endcase
        end else begin
            alu_a_in = reg_a_out;
        end

        if (b_is_imm4)
            alu_b_in = imm4;
        else if (b_is_reg)
            alu_b_in = reg_b_out;
        else if (needs_imm16)
            alu_b_in = mem_immediate;
        else
            alu_b_in = 16'd0; /* special with i = 0, b = r0, or a reserved mode */
    end
end

/* memory operand: byte ops address bytes, the bus addresses words */
wire [15:0] mem_ea = alu_result;
wire [15:0] mem_word_addr = mem_byte ? { 1'b0, mem_ea[15:1] } : mem_ea;
wire [15:0] mem_load_data = !mem_byte ? rdata :
                            mem_ea[0] ? { 8'b0, rdata[15:8] } : { 8'b0, rdata[7:0] };

/* value transferred by push for list entry k */
logic [15:0] push_value;
always_comb begin
    case (xfer_k)
        4'd8: push_value = reg_cr;
        4'd9: push_value = pc;
        default: push_value = reg_c_out;
    endcase
end

logic cond_true;
always_comb begin
    case (branch_cc)
        /* eq */ 4'b0000: cond_true = reg_cc_z;
        /* ne */ 4'b0001: cond_true = !reg_cc_z;
     /* cs|hs */ 4'b0010: cond_true = reg_cc_c;
     /* cc|lo */ 4'b0011: cond_true = !reg_cc_c;
        /* mi */ 4'b0100: cond_true = reg_cc_n;
        /* pl */ 4'b0101: cond_true = !reg_cc_n;
        /* vs */ 4'b0110: cond_true = reg_cc_v;
        /* vc */ 4'b0111: cond_true = !reg_cc_v;
        /* hi */ 4'b1000: cond_true = reg_cc_c && !reg_cc_z;
        /* ls */ 4'b1001: cond_true = !reg_cc_c || reg_cc_z;
        /* ge */ 4'b1010: cond_true = reg_cc_n == reg_cc_v;
        /* lt */ 4'b1011: cond_true = reg_cc_n != reg_cc_v;
        /* gt */ 4'b1100: cond_true = !reg_cc_z && (reg_cc_n == reg_cc_v);
        /* le */ 4'b1101: cond_true = reg_cc_z || (reg_cc_n != reg_cc_v);
        /* al */ 4'b1110: cond_true = 1;
        /* nv */ 4'b1111: cond_true = 0;
    endcase
end

always_comb begin
    state_next = state;
    mem_immediate_next = mem_immediate;
    reg_cr_next = reg_cr;
    xfer_list_next = xfer_list;
    xfer_addr_next = xfer_addr;
    xfer_pc_next = xfer_pc;
    xfer_sp_wb_next = xfer_sp_wb;
    xfer_pc_wb_next = xfer_pc_wb;

    s2_pc_next = 16'bX;
    s2_to_s1_take_branch = 0;
    s2_to_s1_stall = 0;

    do_reg_writeback = 0;
    writeback_addr = reg_d;
    writeback_result = 16'bX;

    load_active = 0;
    store_active = 0;
    wdata = 16'bX;
    be = 2'b11;
    load_store_address = 16'bX;

    case (state)
    DECODE, IR_IMMEDIATE: begin
        if (state == DECODE && needs_imm16) begin
            // the b operand is the next word; wait one cycle for it to arrive from stage 1
            state_next = IR_IMMEDIATE;
            mem_immediate_next = s1_ifetch;
        end else begin
            state_next = DECODE;

            if (is_alu) begin
                if (d_special) begin
                    // msr: only addnw may write a special register, and only cr is
                    // writable; every other special d is reserved and leaves cr alone
                    if (alu_op_field == 4'b0000 && reg_d == 3'd3)
                        reg_cr_next = alu_result;
                end else begin
                    reg_cr_next[15:12] = alu_cc;
                    do_reg_writeback = 1;
                    writeback_result = alu_result;
                end
            end else if (is_jal) begin
                if (!d_special) begin
                    do_reg_writeback = 1;
                    writeback_result = pc;
                    s2_pc_next = alu_result;
                    s2_to_s1_take_branch = 1;
                    state_next = BRANCH_DELAY;
                end
            end else if (is_jal_short) begin
                do_reg_writeback = 1;
                writeback_addr = 3'd6;
                writeback_result = pc;
                s2_pc_next = pc + jal_short_offset;
                s2_to_s1_take_branch = 1;
                state_next = BRANCH_DELAY;
            end else if (is_branch) begin
                if (is_cr_mask) begin
                    reg_cr_next[7:0] = cr_mask_set ? (reg_cr[7:0] | cr_mask) : (reg_cr[7:0] & ~cr_mask);
                end else if (cond_true) begin
                    s2_pc_next = pc + branch_offset;
                    s2_to_s1_take_branch = 1;
                    // wait one cycle, consuming the instruction the fetcher has already grabbed
                    state_next = BRANCH_DELAY;
                end
            end else if (is_mem) begin
                // put the address (and data) on the bus, then refetch the displaced instruction word
                load_store_address = mem_word_addr;
                s2_to_s1_stall = 1;
                state_next = LS1;
                if (mem_store) begin
                    store_active = 1;
                    if (mem_byte) begin
                        wdata = { reg_c_out[7:0], reg_c_out[7:0] };
                        be = mem_ea[0] ? 2'b10 : 2'b01;
                    end else begin
                        wdata = reg_c_out;
                    end
                end else begin
                    load_active = 1;
                end
            end else if (is_push || is_pop) begin
                xfer_list_next = { ir[10], ir[8], ir[7:0] };
                xfer_addr_next = reg_c_out; /* r7 */
                xfer_sp_wb_next = is_push || !ir[7]; /* a popped r7 keeps its loaded value */
                xfer_pc_wb_next = is_pop && ir[10];
                if ({ ir[10], ir[8], ir[7:0] } != 10'd0) begin
                    s2_to_s1_stall = 1;
                    state_next = is_push ? XFER_PUSH : XFER_POP_ADDR;
                end
            end
            // anything else is a reserved encoding and executes as a nop
        end
    end
    LS1: begin
        // load data is on the bus; the fetcher re-issues the displaced instruction fetch
        s2_to_s1_stall = 1;
        state_next = LS2;
        if (!mem_store) begin
            do_reg_writeback = 1;
            writeback_result = mem_load_data;
        end
    end
    LS2: begin
        state_next = DECODE;
    end
    BRANCH_DELAY: begin
        state_next = DECODE;
    end
    XFER_PUSH: begin
        s2_to_s1_stall = 1;
        load_store_address = xfer_addr - 16'd1;
        store_active = 1;
        wdata = push_value;
        xfer_addr_next = xfer_addr - 16'd1;
        xfer_list_next = xfer_list_less_k;
        state_next = (xfer_list_less_k == 10'd0) ? XFER_END1 : XFER_PUSH;
    end
    XFER_POP_ADDR: begin
        s2_to_s1_stall = 1;
        load_store_address = xfer_addr;
        load_active = 1;
        state_next = XFER_POP_DATA;
    end
    XFER_POP_DATA: begin
        s2_to_s1_stall = 1;
        case (xfer_k)
            4'd8: reg_cr_next = rdata;
            4'd9: xfer_pc_next = rdata;
            default: begin
                do_reg_writeback = 1;
                writeback_addr = xfer_k[2:0];
                writeback_result = rdata;
            end
        endcase
        xfer_addr_next = xfer_addr + 16'd1;
        xfer_list_next = xfer_list_less_k;
        state_next = (xfer_list_less_k == 10'd0) ? XFER_END1 : XFER_POP_ADDR;
    end
    XFER_END1: begin
        // r7 takes the final address unless it was itself in the list; a popped pc
        // redirects the fetcher, otherwise the displaced instruction word is refetched
        if (xfer_sp_wb) begin
            do_reg_writeback = 1;
            writeback_addr = 3'd7;
            writeback_result = xfer_addr;
        end
        if (xfer_pc_wb) begin
            s2_pc_next = xfer_pc;
            s2_to_s1_take_branch = 1;
        end else begin
            s2_to_s1_stall = 1;
        end
        state_next = XFER_END2;
    end
    XFER_END2: begin
        state_next = DECODE;
    end
    default: state_next = DECODE;
    endcase
end

always_ff @(posedge clk) begin
    if (rst) begin
        ir <= 0;
        state <= DECODE;
        mem_immediate <= 0;
        reg_cr <= 0;
        xfer_list <= 0;
        xfer_addr <= 0;
        xfer_pc <= 0;
        xfer_sp_wb <= 0;
        xfer_pc_wb <= 0;
    end else begin
        // fetch the next instruction from stage 1
        if (state_next == DECODE) begin
            if (s1_ifetch_valid) begin
                ir <= s1_ifetch;
            end else begin
                ir <= 0; // nop
            end
        end
        state <= state_next;
        mem_immediate <= mem_immediate_next;
        reg_cr <= reg_cr_next;
        xfer_list <= xfer_list_next;
        xfer_addr <= xfer_addr_next;
        xfer_pc <= xfer_pc_next;
        xfer_sp_wb <= xfer_sp_wb_next;
        xfer_pc_wb <= xfer_pc_wb_next;
    end
end

/* register file */
regfile regs(
    .clk(clk),
    .rst(rst),

    .raddr_a(raddr_a),
    .rdata_a(reg_a_out),

    .raddr_b(reg_b),
    .rdata_b(reg_b_out),

    .raddr_c(raddr_c),
    .rdata_c(reg_c_out),

    .we(do_reg_writeback),
    .waddr(writeback_addr),
    .wdata(writeback_result)
);

/* alu */
alu alu(
    .op(alu_op),
    .a(alu_a_in),
    .b(alu_b_in),
    .result(alu_result),
    .cc_in(reg_cr[15:12]),
    .cc_out(alu_cc)
);

endmodule
