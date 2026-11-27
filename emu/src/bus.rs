use std::io::{IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

/// UART registers. 0xF000 reads bit 15 = a byte was waiting, bits 7:0 = that byte,
/// and pops it; writes send bits 7:0. 0xF001 reads the status bits.
pub const UART_DATA: u16 = 0xF000;
pub const UART_STATUS: u16 = 0xF001;
pub const UART_TX_READY: u16 = 1 << 0;
pub const UART_RX_READY: u16 = 1 << 1;
pub const UART_RX_VALID: u16 = 1 << 15;

/// Ctrl-], which ends the run when stdin is a terminal (the terminal is raw, so
/// Ctrl-C reaches the program as a byte).
const QUIT_BYTE: u8 = 0x1d;

/// The UART receiver reads stdin. It starts at the program's first read of the
/// data register; until then status bit 1 reads 0. A terminal is put in raw mode
/// (no echo, no line buffering) then, and restored on drop.
struct UartRx {
    rx: Receiver<u8>,
    head: Option<u8>,
    eof: bool,
    tty_saved: Option<String>,
}

impl UartRx {
    fn start(quit: Arc<AtomicBool>) -> Self {
        let tty = std::io::stdin().is_terminal();
        let tty_saved = if tty {
            let saved = Command::new("stty")
                .arg("-g")
                .stdin(Stdio::inherit())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            if saved.is_some() {
                let _ = Command::new("stty")
                    .args(["raw", "-echo"])
                    .stdin(Stdio::inherit())
                    .status();
                eprint!("[emu: terminal is raw, Ctrl-] quits]\r\n");
            }
            saved
        } else {
            None
        };

        /* the reader catches the quit byte itself, so it works even while the
         * program isn't reading the UART */
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut stdin = std::io::stdin().lock();
            let mut buf = [0u8; 256];
            while let Ok(n) = stdin.read(&mut buf) {
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    if tty && b == QUIT_BYTE {
                        quit.store(true, Ordering::Relaxed);
                    } else if tx.send(b).is_err() {
                        return;
                    }
                }
            }
        });

        Self { rx, head: None, eof: false, tty_saved }
    }

    /// Fill head from the reader. With wait, block up to 1 ms for a byte, so a
    /// program spinning on the data register doesn't spin the host.
    fn fill(&mut self, wait: bool) {
        if self.head.is_some() || self.eof {
            return;
        }
        if wait {
            match self.rx.recv_timeout(Duration::from_millis(1)) {
                Ok(b) => self.head = Some(b),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.eof = true,
            }
        } else {
            match self.rx.try_recv() {
                Ok(b) => self.head = Some(b),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.eof = true,
            }
        }
    }
}

impl Drop for UartRx {
    fn drop(&mut self) {
        if let Some(saved) = &self.tty_saved {
            let _ = Command::new("stty").arg(saved).stdin(Stdio::inherit()).status();
        }
    }
}

pub struct Bus {
    pub memory: [u16; 0xF000],
    pub trace_mem: bool,
    /// A data register read found piped input used up.
    stop: bool,
    /// Ctrl-] on a terminal, set by the reader thread.
    quit: Arc<AtomicBool>,
    uart_rx: Option<UartRx>,
}

impl Bus {
    pub fn new(trace_mem: bool) -> Self {
        Self {
            memory: [0; 0xF000],
            trace_mem,
            stop: false,
            quit: Arc::new(AtomicBool::new(false)),
            uart_rx: None,
        }
    }

    /// The run should end: Ctrl-] on a terminal, or a data register read after
    /// piped input ran out.
    pub fn stopped(&self) -> bool {
        self.stop || self.quit.load(Ordering::Relaxed)
    }

    /// Read without device side effects (I/O reads as 0), for the decoder's
    /// fetch of an instruction's immediate word.
    pub fn peek(&self, addr: u16) -> u16 {
        let val = if addr < 0xF000 { self.memory[addr as usize] } else { 0 };
        if self.trace_mem {
            println!("Mem Read: [{:#06x}] -> {:#06x}", addr, val);
        }
        val
    }

    pub fn read(&mut self, addr: u16) -> u16 {
        let val = if addr < 0xF000 {
            self.memory[addr as usize]
        } else if addr == UART_DATA {
            let quit = self.quit.clone();
            let rx = self.uart_rx.get_or_insert_with(|| UartRx::start(quit));
            rx.fill(true);
            match rx.head.take() {
                Some(b) => UART_RX_VALID | b as u16,
                None => {
                    if rx.eof {
                        self.stop = true;
                    }
                    0
                }
            }
        } else if addr == UART_STATUS {
            let rx_ready = match self.uart_rx.as_mut() {
                Some(rx) => {
                    rx.fill(false);
                    rx.head.is_some()
                }
                None => false,
            };
            UART_TX_READY | if rx_ready { UART_RX_READY } else { 0 }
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
        } else if addr == UART_DATA {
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
