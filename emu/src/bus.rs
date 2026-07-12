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
}
