use std::io::Write;

pub struct Bus {
    pub memory: [u16; 0xF000],
    pub trace_mem: bool,
}

impl Bus {
    pub fn new(trace_mem: bool) -> Self {
        Self {
            memory: [0; 0xF000],
            trace_mem,
        }
    }

    pub fn read(&self, addr: u16) -> u16 {
        let val = if addr < 0xF000 {
            self.memory[addr as usize]
        } else if addr == 0xF001 {
            1 // UART TX Ready
        } else {
            0
        };
        if self.trace_mem {
            println!("Mem Read: [{:#06x}] -> {:#06x}", addr, val);
        }
        val
    }

    pub fn write(&mut self, addr: u16, val: u16) {
        if self.trace_mem {
            println!("Mem Write: [{:#06x}] <- {:#06x}", addr, val);
        }
        if addr < 0xF000 {
            self.memory[addr as usize] = val;
        } else if addr == 0xF000 {
            print!("{}", (val & 0xFF) as u8 as char);
            std::io::stdout().flush().unwrap();
        }
    }

    // Byte addressing: word = addr >> 1, byte 0 is the low 8 bits of the word.
    // A 16 bit byte address only reaches words 0-0x7FFF; the MMIO guard covers
    // any future widening (byte access to MMIO is undefined: reads 0, writes are dropped).

    pub fn read_byte(&self, addr: u16) -> u8 {
        let word = addr >> 1;
        let val = if word < 0xF000 {
            (self.memory[word as usize] >> ((addr & 1) * 8)) as u8
        } else {
            0
        };
        if self.trace_mem {
            println!("Mem ReadB: [{:#06x}] -> {:#04x}", addr, val);
        }
        val
    }

    pub fn write_byte(&mut self, addr: u16, val: u8) {
        if self.trace_mem {
            println!("Mem WriteB: [{:#06x}] <- {:#04x}", addr, val);
        }
        let word = addr >> 1;
        if word < 0xF000 {
            let shift = (addr & 1) * 8;
            let old = self.memory[word as usize];
            self.memory[word as usize] = (old & !(0xFF << shift)) | ((val as u16) << shift);
        }
    }
}
