use clap::Parser;
use std::fs::File;
use std::io::{Read, Write};

mod bus;
mod cpu;
mod decode;

use bus::Bus;
use cpu::Cpu;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Path to the binary file to execute
    file: String,

    /// Word address to load the binary (default: 0)
    #[arg(short, long, default_value_t = 0)]
    load_addr: u16,

    /// Enable instruction tracing
    #[arg(long)]
    trace_inst: bool,

    /// Enable memory access tracing
    #[arg(long)]
    trace_mem: bool,

    /// Enable CPU register state tracing
    #[arg(long)]
    trace_regs: bool,

    /// Write the final RAM contents (0xF000 words, native endian) to this file on exit
    #[arg(long)]
    dump_mem: Option<String>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let mut bus = Bus::new(args.trace_mem);

    // Load binary
    let mut file = File::open(&args.file)?;
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)?;

    if buffer.len() % 2 != 0 {
        anyhow::bail!("Binary file size must be a multiple of 2 (16-bit words)");
    }

    let load_addr = args.load_addr as usize;
    let word_count = buffer.len() / 2;

    if load_addr + word_count > 0xF000 {
        anyhow::bail!("Binary file too large to fit in memory at the given load address");
    }

    for i in 0..word_count {
        let byte1 = buffer[i * 2];
        let byte2 = buffer[i * 2 + 1];
        let word = u16::from_be_bytes([byte1, byte2]);
        bus.memory[load_addr + i] = word;
    }

    let mut cpu = Cpu::new(bus, args.trace_inst, args.trace_regs);
    cpu.write_reg(decode::Reg::Pc, args.load_addr);

    // Run emulator loop
    while cpu.step() && !cpu.bus.stopped() {
        // Run until instruction decoding fails, invalid opcode, branch to self, or
        // the UART input ends (see bus.rs)
    }

    if let Some(path) = args.dump_mem {
        let mut out = File::create(&path)?;
        let words = &cpu.bus.memory;
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
        out.write_all(&bytes)?;
    }

    Ok(())
}
