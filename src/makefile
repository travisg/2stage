
SRC := \
	$(wildcard *.asm)

OUT := \
	$(patsubst %.asm,%.hex,$(SRC)) \
	$(patsubst %.asm,%.hex2,$(SRC)) \
	$(patsubst %.asm,%.bin,$(SRC))

ASM := ../asm/target/release/asm

#$(warning OUT = $(OUT))

all: $(OUT)

clean:
	rm -f -- $(OUT)

%.hex: %.asm $(ASM)
	$(ASM) -x $@ $<

%.hex2: %.asm $(ASM)
	$(ASM) -X $@ $<

%.bin: %.asm $(ASM)
	$(ASM) -o $@ $<

test:
	rm -f test-asm.hex test-asm.hex2 test-asm.bin
	$(MAKE) test-asm.hex test-asm.hex2 test-asm.bin
	diff -u test-asm.hex.gold test-asm.hex
	diff -u test-asm.hex2.gold test-asm.hex2
	cmp test-asm.bin.gold test-asm.bin
	@echo "Assembler verification passed!"

update-gold:
	rm -f test-asm.hex test-asm.hex2 test-asm.bin
	$(MAKE) test-asm.hex test-asm.hex2 test-asm.bin
	cp test-asm.hex test-asm.hex.gold
	cp test-asm.hex2 test-asm.hex2.gold
	cp test-asm.bin test-asm.bin.gold
	@echo "Golden files updated!"

.PHONY: all clean test update-gold

