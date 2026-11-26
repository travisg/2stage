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

sim: $(SIMULATOR) $(BUILD)/test.hex
	./$(SIMULATOR) -im $(BUILD)/test.hex

../src/test.hex:
	make -C ../src

$(BUILD)/test.hex: ../src/test.hex
	mkdir -p $(dir $@)
	ln -f $< $@

.PHONY: vcd wave sim alu-test check

vcd: $(TESTBENCH)
	cd $(BUILD); \
	./Vtestbench

wave: vcd
	gtkwave $(BUILD)/trace.vcd

clean::
	rm -rf $(BUILD) $(EXTRADEPS)
