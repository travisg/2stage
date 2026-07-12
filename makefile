all: asm src rtl emu

clean:
	$(MAKE) -C asm clean || true
	$(MAKE) -C src clean || true
	$(MAKE) -C rtl clean || true
	$(MAKE) -C emu clean || true

asm:
	$(MAKE) -C asm

src: asm
	$(MAKE) -C src

rtl: asm
	$(MAKE) -C rtl

emu:
	$(MAKE) -C emu

test: asm src emu
	$(MAKE) -C src test

update-gold: asm src
	$(MAKE) -C src update-gold

.PHONY: all clean test update-gold
.PHONY: asm src rtl emu

