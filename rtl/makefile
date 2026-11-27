BUILD := build
TESTBENCH := $(BUILD)/Vtestbench
SIMULATOR := $(BUILD)/Vsim

SRC := \
	alu.v \
	cpu.v \
	memory.v \
	regfile.v

TEST_SRC = testbench.v
SIM_SRC = sim.v dpi_memory.v

all: $(TESTBENCH) $(SIMULATOR)

$(TESTBENCH): $(TEST_SRC) $(SRC) testbench.cpp $(BUILD)/test.hex
	mkdir -p $(dir $@)
	verilator -Wno-fatal --top-module testbench --Mdir $(dir $@) -Icpu --exe testbench.cpp --cc -CFLAGS "-DTRACE=1" --trace $(TEST_SRC) $(SRC)
	make -C $(dir $@) -f Vtestbench.mk

$(SIMULATOR): $(SIM_SRC) $(SRC) sim.cpp
	mkdir -p $(dir $@)
	verilator -Wno-fatal --top-module sim --Mdir $(dir $@) -Icpu --exe sim.cpp --cc -CFLAGS "-DSIMULATION -DTRACE=0" --trace $(SIM_SRC) $(SRC)
	make -C $(dir $@) -f Vsim.mk

ALU_TEST := $(BUILD)/alu/Valu

$(ALU_TEST): alu.v alu_test.cpp
	mkdir -p $(dir $@)
	verilator -Wall --top-module alu --Mdir $(dir $@) --exe alu_test.cpp --cc alu.v
	make -C $(dir $@) -f Valu.mk

alu-test: $(ALU_TEST)
	./$(ALU_TEST)

# differential check: run programs on the emulator and the RTL, compare RAM images
CHECK_PROGS := isatest test
EMU := ../emu/target/release/emu

check: $(SIMULATOR)
	@$(MAKE) -s -C ../emu
	@for p in $(CHECK_PROGS); do \
		$(MAKE) -s -C ../src $$p.hex $$p.bin; \
		$(EMU) ../src/$$p.bin --dump-mem $(BUILD)/$$p.emu.mem > /dev/null; \
		./$(SIMULATOR) -im ../src/$$p.hex -om $(BUILD)/$$p.rtl.mem; \
		if cmp -n 122880 $(BUILD)/$$p.emu.mem $(BUILD)/$$p.rtl.mem; then \
			echo "$$p: RTL matches emulator"; \
		else \
			echo "$$p: MISMATCH"; exit 1; \
		fi; \
	done

# The Nexys A7 top in Verilator with its UART attached (nexsys_uart_test.cpp);
# build/nexsys-<prog>/Vtop has src/<prog>.hex in RAM.
NEXSYS_TOP := nexsys-a7/nexsys-a7.srcs/sources_1/new/top.sv
NEXSYS_DEPS := $(NEXSYS_TOP) uart_tx.v uart_rx.v $(SRC) nexsys_uart_test.cpp
NEXSYS_BYTES := 70

$(BUILD)/nexsys-%/Vtop: $(NEXSYS_DEPS)
	mkdir -p $(dir $@)
	verilator -Wno-fatal --top-module top --Mdir $(dir $@) --exe nexsys_uart_test.cpp --cc -O3 \
		-GMEMH_FILE='"../src/$*.hex"' $(NEXSYS_TOP) uart_tx.v uart_rx.v $(SRC)
	make -C $(dir $@) -f Vtop.mk

# src/uart.asm: decode the UART pin, compare with what the emulator prints
nexsys-uart-test: $(BUILD)/nexsys-uart/Vtop
	@$(MAKE) -s -C ../emu
	@$(MAKE) -s -C ../src uart.hex uart.bin
	@$(EMU) ../src/uart.bin 2>/dev/null | head -c $(NEXSYS_BYTES) > $(BUILD)/uart.emu.txt
	./$(BUILD)/nexsys-uart/Vtop -n $(NEXSYS_BYTES) > $(BUILD)/uart.rtl.txt
	@if cmp $(BUILD)/uart.emu.txt $(BUILD)/uart.rtl.txt; then \
		echo "nexsys uart: RTL matches emulator"; \
	else \
		echo "nexsys uart: MISMATCH"; exit 1; \
	fi

# src/monitor.asm: type monitor_session.txt at it on both, compare the transcripts
nexsys-monitor-test: $(BUILD)/nexsys-monitor/Vtop
	@$(MAKE) -s -C ../emu
	@$(MAKE) -s -C ../src monitor.hex monitor.bin
	@$(EMU) ../src/monitor.bin < monitor_session.txt > $(BUILD)/monitor.emu.txt
	./$(BUILD)/nexsys-monitor/Vtop -i monitor_session.txt > $(BUILD)/monitor.rtl.txt
	@if cmp $(BUILD)/monitor.emu.txt $(BUILD)/monitor.rtl.txt; then \
		echo "nexsys monitor: RTL matches emulator"; \
	else \
		echo "nexsys monitor: MISMATCH"; exit 1; \
	fi

sim: $(SIMULATOR) $(BUILD)/test.hex
	./$(SIMULATOR) -im $(BUILD)/test.hex

../src/test.hex:
	make -C ../src

$(BUILD)/test.hex: ../src/test.hex
	mkdir -p $(dir $@)
	ln -f $< $@

.PHONY: vcd wave sim alu-test check nexsys-uart-test nexsys-monitor-test

vcd: $(TESTBENCH)
	cd $(BUILD); \
	./Vtestbench

wave: vcd
	gtkwave $(BUILD)/trace.vcd

clean::
	rm -rf $(BUILD) $(EXTRADEPS)
