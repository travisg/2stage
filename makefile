all: asm src rtl

clean:
	$(MAKE) -C asm clean || true
	$(MAKE) -C src clean || true
	$(MAKE) -C rtl clean || true

asm:
	$(MAKE) -C asm

src: asm
	$(MAKE) -C src

rtl: asm
	$(MAKE) -C rtl


.PHONY: all clean
.PHONY: asm src rtl

