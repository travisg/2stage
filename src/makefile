
SRC := \
	$(wildcard *.asm)

OUT := \
	$(patsubst %.asm,%.hex,$(SRC)) \
	$(patsubst %.asm,%.hex2,$(SRC)) \
	$(patsubst %.asm,%.bin,$(SRC))

#$(warning OUT = $(OUT))

all: $(OUT)

clean:
	rm -f -- $(OUT)

%.hex: %.asm
	../asm/target/release/asm -x $@ $<

%.hex2: %.asm
	../asm/target/release/asm -X $@ $<

%.bin: %.asm
	../asm/target/release/asm -o $@ $<

.PHONY: all clean

