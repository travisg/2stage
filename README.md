# 2stage
A simple 2 stage cpu in verilog

8 16-bit general purpose registers, 16 bit address/data bus.

## Files/Paths to note
* [isa.txt](isa.txt) - The instruction set
* [rtl](rtl) - Verilog implementation
  * [rtl/de2-115](rtl/de2-115) - Altera Quartus project for the DE2-115 fpga board
  * [rtl/nexsys-a7](rtl/nexsys-a7) - Xilinx Vivado project for the Digilent Nexys A7-100T
* [asm](asm) - Rust based assembler
* [emu](emu) - Rust based emulator
* [src](src) - Assembly code

## Requirements

[Verilator](http://www.veripool.org/wiki/verilator) required for implementation of test bench and simulator.

FPGA projects build with Quartus Prime Lite 22.1 (DE2-115) and Vivado 2025.1 (Nexys A7).
