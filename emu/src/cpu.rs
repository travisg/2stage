use crate::bus::Bus;
use crate::decode::{BMode, Instruction, Opcode, Reg, decode, push_pop_reg};

pub struct Cpu {
    pub regs: [u16; 10], // r0-r7, pc, cr
    pub bus: Bus,
    pub trace_inst: bool,
    pub trace_regs: bool,
}

impl Cpu {
    pub fn new(bus: Bus, trace_inst: bool, trace_regs: bool) -> Self {
        Self {
            regs: [0; 10],
            bus,
            trace_inst,
            trace_regs,
        }
    }

    pub fn read_reg(&self, reg: Reg) -> u16 {
        if let Reg::R(0) = reg {
            0
        } else {
            self.regs[reg.to_u8() as usize]
        }
    }

    pub fn write_reg(&mut self, reg: Reg, val: u16) {
        if let Reg::R(0) = reg {
            return;
        }
        self.regs[reg.to_u8() as usize] = val;
    }

    // NZCV occupy cr[15:12]; the low bits are control state.
    const CR_N: u16 = 1 << 15;
    const CR_Z: u16 = 1 << 14;
    const CR_C: u16 = 1 << 13;
    const CR_V: u16 = 1 << 12;
    const CR_FLAGS: u16 = Self::CR_N | Self::CR_Z | Self::CR_C | Self::CR_V;

    pub fn get_nzcv(&self) -> (bool, bool, bool, bool) {
        let cr = self.read_reg(Reg::Cr);
        let n = (cr & Self::CR_N) != 0;
        let z = (cr & Self::CR_Z) != 0;
        let c = (cr & Self::CR_C) != 0;
        let v = (cr & Self::CR_V) != 0;
        (n, z, c, v)
    }

    pub fn set_nzcv(&mut self, n: bool, z: bool, c: bool, v: bool) {
        let mut cr = self.read_reg(Reg::Cr) & !Self::CR_FLAGS;
        if n {
            cr |= Self::CR_N;
        }
        if z {
            cr |= Self::CR_Z;
        }
        if c {
            cr |= Self::CR_C;
        }
        if v {
            cr |= Self::CR_V;
        }
        self.write_reg(Reg::Cr, cr);
    }

    pub fn dump_regs(&self) {
        let (n, z, c, v) = self.get_nzcv();
        let flags = format!("{}{}{}{}", if n { "N" } else { "-" }, if z { "Z" } else { "-" }, if c { "C" } else { "-" }, if v { "V" } else { "-" });
        println!("r0: 0000 r1: {:04x} r2: {:04x} r3: {:04x} r4: {:04x} r5: {:04x} r6: {:04x} r7: {:04x}",
            self.regs[1], self.regs[2], self.regs[3], self.regs[4], self.regs[5], self.regs[6], self.regs[7]);
        println!("pc: {:04x} cr: {:04x} [{}]", self.regs[8], self.regs[9], flags);
    }

    pub fn check_cond(&self, cond: u8) -> bool {
        let (n, z, c, v) = self.get_nzcv();
        match cond {
            0b0000 => z,              // eq
            0b0001 => !z,             // ne
            0b0010 => c,              // cs/hs
            0b0011 => !c,             // cc/lo
            0b0100 => n,              // mi
            0b0101 => !n,             // pl
            0b0110 => v,              // vs
            0b0111 => !v,             // vc
            0b1000 => c && !z,        // hi
            0b1001 => !c || z,        // ls
            0b1010 => n == v,         // ge
            0b1011 => n != v,         // lt
            0b1100 => !z && (n == v), // gt
            0b1101 => z || (n != v),  // le
            0b1110 => true,           // al
            0b1111 => false,          // nv
            _ => false,
        }
    }

    // push/pop list bits in frame order, lowest address first: r0..r7, cr, pc.
    const FRAME_ORDER: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10];

    pub fn step(&mut self) -> bool {
        let current_pc = self.read_reg(Reg::Pc);
        let word = self.bus.read(current_pc);
        let inst = decode(word, &self.bus, current_pc);

        if self.trace_regs {
            self.dump_regs();
        }

        if self.trace_inst {
            println!("PC: {:#06x}  Inst: {:#06x}  {}", current_pc, word, inst);
        }

        // pc reads as the address of the following instruction from here on.
        let next_pc = current_pc.wrapping_add(inst.length());
        self.write_reg(Reg::Pc, next_pc);

        match inst {
            Instruction::Invalid(reason) => {
                println!(
                    "Invalid instruction {:#06x} at PC {:#06x} ({}). Halting.",
                    word, current_pc, reason
                );
                return false;
            }
            Instruction::Branch { cond, offset, .. } => {
                if self.check_cond(cond) {
                    let target = next_pc.wrapping_add(offset as u16);
                    if target == current_pc {
                        println!("Branch to self at PC {:#06x}. Halting.", current_pc);
                        return false;
                    }
                    self.write_reg(Reg::Pc, target);
                }
            }
            Instruction::CrMask { set, mask, .. } => {
                let cr = self.read_reg(Reg::Cr);
                let mask = mask as u16;
                self.write_reg(Reg::Cr, if set { cr | mask } else { cr & !mask });
            }
            Instruction::JalShort { offset, .. } => {
                self.write_reg(Reg::R(6), next_pc);
                let target = next_pc.wrapping_add(offset as u16);
                if target == current_pc {
                    println!("Branch to self (jal) at PC {:#06x}. Halting.", current_pc);
                    return false;
                }
                self.write_reg(Reg::Pc, target);
            }
            Instruction::MemImm7 {
                op, d, base, offset, ..
            } => {
                let addr = self.read_reg(base).wrapping_add(offset);
                match op {
                    Opcode::Ldr => {
                        let val = self.bus.read(addr);
                        self.write_reg(d, val);
                    }
                    Opcode::Str => self.bus.write(addr, self.read_reg(d)),
                    _ => unreachable!(),
                }
            }
            Instruction::Push { regs, .. } => {
                // Full descending: pc is stored first (highest address), r0 last, so
                // r0 ends up at the new sp. r7 stores its value from before the push.
                let original_sp = self.read_reg(Reg::R(7));
                let mut addr = original_sp;
                for bit in Self::FRAME_ORDER.iter().rev() {
                    if regs & (1 << bit) != 0 {
                        addr = addr.wrapping_sub(1);
                        let val = if *bit == 7 {
                            original_sp
                        } else {
                            self.read_reg(push_pop_reg(*bit))
                        };
                        self.bus.write(addr, val);
                    }
                }
                self.write_reg(Reg::R(7), addr);
            }
            Instruction::Pop { regs, .. } => {
                // Loads from sp upward through an internal address counter. A popped
                // r7 replaces the counter after the last transfer; a popped pc is the
                // final action.
                let mut addr = self.read_reg(Reg::R(7));
                let mut new_sp = None;
                let mut new_pc = None;
                for bit in Self::FRAME_ORDER {
                    if regs & (1 << bit) != 0 {
                        let val = self.bus.read(addr);
                        addr = addr.wrapping_add(1);
                        match bit {
                            7 => new_sp = Some(val),
                            10 => new_pc = Some(val),
                            _ => self.write_reg(push_pop_reg(bit), val),
                        }
                    }
                }
                self.write_reg(Reg::R(7), new_sp.unwrap_or(addr));

                if let Some(target) = new_pc {
                    if target == current_pc {
                        println!(
                            "Branch to self (pop pc) at PC {:#06x}. Halting.",
                            current_pc
                        );
                        return false;
                    }
                    self.write_reg(Reg::Pc, target);
                }
            }
            Instruction::Alu { op, d, a, b, .. } => {
                let a_val = self.read_reg(a);
                let b_val = match b {
                    BMode::Reg(r) => self.read_reg(r),
                    BMode::Imm(v) => v,
                };

                let mut d_val = 0;
                let (mut n, mut z, mut c, mut v) = self.get_nzcv();
                let mut writeback = true;

                match op {
                    Opcode::Addnw | Opcode::Add => {
                        let res = (a_val as u32) + (b_val as u32);
                        d_val = res as u16;
                        if op == Opcode::Add {
                            n = (d_val & 0x8000) != 0;
                            z = d_val == 0;
                            c = res > 0xFFFF;
                            v = (((a_val ^ b_val) & 0x8000) == 0)
                                && (((a_val ^ d_val) & 0x8000) != 0);
                        }
                    }
                    Opcode::Adc => {
                        let carry = if c { 1 } else { 0 };
                        let res = (a_val as u32) + (b_val as u32) + carry;
                        d_val = res as u16;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                        c = res > 0xFFFF;
                        v = (((a_val ^ b_val) & 0x8000) == 0) && (((a_val ^ d_val) & 0x8000) != 0);
                    }
                    Opcode::Sub => {
                        let res = (a_val as u32).wrapping_sub(b_val as u32);
                        d_val = res as u16;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                        c = a_val >= b_val;
                        v = (((a_val ^ b_val) & 0x8000) != 0) && (((a_val ^ d_val) & 0x8000) != 0);
                    }
                    Opcode::Sbc => {
                        let carry = if c { 1 } else { 0 };
                        let res = (a_val as u32)
                            .wrapping_sub(b_val as u32)
                            .wrapping_sub(1)
                            .wrapping_add(carry);
                        d_val = res as u16;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                        c = (a_val as u32) >= (b_val as u32 + 1 - carry);
                        v = (((a_val ^ b_val) & 0x8000) != 0) && (((a_val ^ d_val) & 0x8000) != 0);
                    }
                    Opcode::And => {
                        d_val = a_val & b_val;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Or => {
                        d_val = a_val | b_val;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Xor => {
                        d_val = a_val ^ b_val;
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Lsl => {
                        let shift = b_val;
                        if shift == 0 {
                            d_val = a_val;
                        } else if shift < 16 {
                            d_val = a_val << shift;
                            c = (a_val & (1 << (16 - shift))) != 0;
                        } else if shift == 16 {
                            d_val = 0;
                            c = (a_val & 1) != 0;
                        } else {
                            d_val = 0;
                            c = false;
                        }
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Lsr => {
                        let shift = b_val;
                        if shift == 0 {
                            d_val = a_val;
                        } else if shift < 16 {
                            d_val = a_val >> shift;
                            c = (a_val & (1 << (shift - 1))) != 0;
                        } else if shift == 16 {
                            d_val = 0;
                            c = (a_val & 0x8000) != 0;
                        } else {
                            d_val = 0;
                            c = false;
                        }
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Asr => {
                        let shift = b_val;
                        let a_signed = a_val as i16;
                        if shift == 0 {
                            d_val = a_val;
                        } else if shift < 16 {
                            d_val = (a_signed >> shift) as u16;
                            c = (a_val & (1 << (shift - 1))) != 0;
                        } else {
                            d_val = (a_signed >> 15) as u16;
                            c = (d_val & 1) != 0;
                        }
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Ror => {
                        let shift = b_val & 15;
                        d_val = if shift == 0 {
                            a_val
                        } else {
                            (a_val >> shift) | (a_val << (16 - shift))
                        };
                        if shift != 0 {
                            c = (a_val & (1 << (shift - 1))) != 0;
                        }
                        n = (d_val & 0x8000) != 0;
                        z = d_val == 0;
                    }
                    Opcode::Jal => {
                        // Link first, then redirect; d = r0 discards the link.
                        self.write_reg(d, next_pc);
                        let target = a_val.wrapping_add(b_val);
                        if target == current_pc {
                            println!("Branch to self (jal) at PC {:#06x}. Halting.", current_pc);
                            return false;
                        }
                        self.write_reg(Reg::Pc, target);
                        writeback = false;
                    }
                    Opcode::Ldr => {
                        let addr = a_val.wrapping_add(b_val);
                        d_val = self.bus.read(addr);
                    }
                    Opcode::Str => {
                        let addr = a_val.wrapping_add(b_val);
                        self.bus.write(addr, self.read_reg(d));
                        writeback = false;
                    }
                    Opcode::Ldrb => {
                        let addr = a_val.wrapping_add(b_val);
                        d_val = self.bus.read_byte(addr) as u16;
                    }
                    Opcode::Strb => {
                        let addr = a_val.wrapping_add(b_val);
                        self.bus.write_byte(addr, self.read_reg(d) as u8);
                        writeback = false;
                    }
                }

                if writeback {
                    self.write_reg(d, d_val);
                }

                if op.sets_flags() {
                    self.set_nzcv(n, z, c, v);
                }
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::Reg;

    // Cpu with `words` loaded at `at` and pc pointing at the first one.
    fn cpu_with(words: &[u16], at: u16) -> Cpu {
        let mut bus = Bus::new(false);
        for (i, w) in words.iter().enumerate() {
            bus.write(at + i as u16, *w);
        }
        let mut cpu = Cpu::new(bus, false, false);
        cpu.write_reg(Reg::Pc, at);
        cpu
    }

    #[test]
    fn test_cpu_add_sets_flags() {
        // add r1, r2, r3 -> op=1 (Add), d=1, a=2, b=r3
        // top5 = 00001, d=001, a=010, b_mode = 10011 (reg 3)
        // word = (1 << 11) | (1 << 8) | (2 << 5) | (0x13) = 0x0953
        let mut cpu = cpu_with(&[0x0953, 0xFFFF], 0);
        cpu.write_reg(Reg::R(2), 0xFFFF);
        cpu.write_reg(Reg::R(3), 0x0001);

        assert!(cpu.step()); // Executes `add r1, r2, r3`

        assert_eq!(cpu.read_reg(Reg::R(1)), 0);
        let cr = cpu.read_reg(Reg::Cr);
        // NZCV = cr[15:12] -> N=0, Z=1, C=1, V=0 -> 0110
        assert_eq!(cr >> 12, 0b0110);

        assert!(!cpu.step()); // Halts on invalid 0xFFFF
    }

    // Execute a single `ror r1, r2, r3` with r2=a, r3=b and initial flags
    // N=0 Z=0 C=c_in V=v_in; returns (result, n, z, c, v).
    fn run_ror(a: u16, b: u16, c_in: bool, v_in: bool) -> (u16, bool, bool, bool, bool) {
        // ror r1, r2, r3 -> top5 = 01011, d=001, a=010, b_mode = 10011 (reg 3)
        // word = (0x0B << 11) | (1 << 8) | (2 << 5) | 0x13 = 0x5953
        let mut cpu = cpu_with(&[0x5953, 0xFFFF], 0);
        cpu.write_reg(Reg::R(2), a);
        cpu.write_reg(Reg::R(3), b);
        cpu.set_nzcv(false, false, c_in, v_in);

        assert!(cpu.step());
        let (n, z, c, v) = cpu.get_nzcv();
        (cpu.read_reg(Reg::R(1)), n, z, c, v)
    }

    #[test]
    fn test_cpu_ror_basic() {
        // 0x8001 ror 1 = 0xC000; C = bit 0 rotated out = 1; N=1
        assert_eq!(run_ror(0x8001, 1, false, false), (0xC000, true, false, true, false));
        // 0x0002 ror 1 = 0x0001; C = bit 0 = 0
        assert_eq!(run_ror(0x0002, 1, true, false), (0x0001, false, false, false, false));
        // 0x0018 ror 4 = 0x8001; C = bit 3 rotated out = 1; N=1
        assert_eq!(run_ror(0x0018, 4, false, false), (0x8001, true, false, true, false));
        // 0 ror 5 = 0; Z=1, C = bit 4 of 0 = 0 (overwritten even though set on entry)
        assert_eq!(run_ror(0x0000, 5, true, false), (0x0000, false, true, false, false));
    }

    #[test]
    fn test_cpu_ror_zero_shift_preserves_carry() {
        // Shift amount of 0: result = a, C preserved unchanged
        assert_eq!(run_ror(0x1234, 0, true, false), (0x1234, false, false, true, false));
        assert_eq!(run_ror(0x1234, 0, false, false), (0x1234, false, false, false, false));
    }

    #[test]
    fn test_cpu_ror_shift_is_modulo_16() {
        // Effective shift = b mod 16; multiples of 16 behave as shift 0 (C preserved)
        assert_eq!(run_ror(0x8000, 16, false, false), (0x8000, true, false, false, false));
        assert_eq!(run_ror(0x8000, 32, true, false), (0x8000, true, false, true, false));
        // 0x0018 ror 20 == ror 4
        assert_eq!(run_ror(0x0018, 20, false, false), (0x8001, true, false, true, false));
    }

    #[test]
    fn test_cpu_ror_preserves_v() {
        assert_eq!(run_ror(0x0002, 1, false, true), (0x0001, false, false, false, true));
    }

    #[test]
    fn test_cpu_imm16_mode() {
        // addnw r1, r2, #0x1234 -> 0x0150 + next word
        let mut cpu = cpu_with(&[0x0150, 0x1234], 0x10);
        cpu.write_reg(Reg::R(2), 0x0001);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x1235);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x12);
    }

    #[test]
    fn test_cpu_mrs_msr() {
        // addnw cr, r2, #0 (0x0359); addnw r1, cr, #0 (0x0178)
        let mut cpu = cpu_with(&[0x0359, 0x0178], 0);
        cpu.write_reg(Reg::R(2), 0xA001);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Cr), 0xA001);
        assert_eq!(cpu.get_nzcv(), (true, false, true, false));
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0xA001);
    }

    #[test]
    fn test_cpu_pc_reads_next_instruction() {
        // addnw r1, pc, #0 (0x0118) at 0x10 -> 0x11
        // addnw r2, pc, #imm16 (0x021A, 5) at 0x11 -> 0x13 + 5
        let mut cpu = cpu_with(&[0x0118, 0x021A, 0x0005], 0x10);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x11);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(2)), 0x18);
    }

    #[test]
    fn test_cpu_jal_reg() {
        // jal r6, r1, #0 (0x6620) at 0x10 with r1 = 0x40
        let mut cpu = cpu_with(&[0x6620], 0x10);
        cpu.write_reg(Reg::R(1), 0x40);
        cpu.set_nzcv(true, false, true, false);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(6)), 0x11);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x40);
        // no flag writeback
        assert_eq!(cpu.get_nzcv(), (true, false, true, false));
    }

    #[test]
    fn test_cpu_jal_pc_relative() {
        // jal r6, pc, #imm16 (0x661A, 0x0005) at 0x10: link = 0x12, target = 0x12 + 5
        let mut cpu = cpu_with(&[0x661A, 0x0005], 0x10);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(6)), 0x12);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x17);
    }

    #[test]
    fn test_cpu_jal_discards_link_to_r0() {
        // jal r0, r1, #0 (0x6020)
        let mut cpu = cpu_with(&[0x6020], 0x10);
        cpu.write_reg(Reg::R(1), 0x40);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(0)), 0);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x40);
    }

    #[test]
    fn test_cpu_jal_to_self_halts() {
        let mut cpu = cpu_with(&[0x6020], 0x10);
        cpu.write_reg(Reg::R(1), 0x10);
        assert!(!cpu.step());
    }

    #[test]
    fn test_cpu_jal_short() {
        // jal #5 (0x6805) at 0x10 -> r6 = 0x11, pc = 0x16
        let mut cpu = cpu_with(&[0x6805], 0x10);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(6)), 0x11);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x16);

        // jal #-2 (0x6FFE) at 0x10 -> pc = 0x0F
        let mut cpu = cpu_with(&[0x6FFE], 0x10);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(6)), 0x11);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x0F);

        // jal #-1 at 0x10 targets itself
        let mut cpu = cpu_with(&[0x6FFF], 0x10);
        assert!(!cpu.step());
    }

    #[test]
    fn test_cpu_ldr_str_sp_imm7() {
        // ldr r1, [r7 + 3] (0xC903); str r1, [r7 + 5] (0xD905)
        let mut cpu = cpu_with(&[0xC903, 0xD905], 0x10);
        cpu.write_reg(Reg::R(7), 0x100);
        cpu.bus.write(0x103, 0xBEEF);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0xBEEF);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x105), 0xBEEF);
    }

    #[test]
    fn test_cpu_ldr_str_pc_imm7() {
        // ldr r2, [pc + 2] (0xCA82) at 0x20 reads 0x21 + 2 = 0x23
        // str r2, [pc + 0] (0xDA80) at 0x21 writes 0x22
        let mut cpu = cpu_with(&[0xCA82, 0xDA80, 0x0000, 0xCAFE], 0x20);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(2)), 0xCAFE);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x22), 0xCAFE);
    }

    #[test]
    fn test_cpu_ldr_str_general() {
        // ldr r1, [r2 + r3] (0xC153); str r1, [r2 + #1] (0xD141);
        // ldr r4, [pc + #imm16] (0xC41A, 0x0003) at 0x12 reads 0x14 + 3
        let mut cpu = cpu_with(&[0xC153, 0xD141, 0xC41A, 0x0003, 0x0000, 0x0000, 0x0000, 0x5555], 0x10);
        cpu.write_reg(Reg::R(2), 0x100);
        cpu.write_reg(Reg::R(3), 0x4);
        cpu.bus.write(0x104, 0x1234);
        cpu.set_nzcv(false, true, false, false);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x1234);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x101), 0x1234);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(4)), 0x5555);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x14);
        // memory ops leave the flags alone
        assert_eq!(cpu.get_nzcv(), (false, true, false, false));
    }

    #[test]
    fn test_cpu_ldrb() {
        // ldrb r1, [r2 + #0] (0xE140); ldrb r1, [r2 + #1] (0xE141); r2 = byte address of word 0x100
        let mut cpu = cpu_with(&[0xE140, 0xE141], 0);
        cpu.write_reg(Reg::R(2), 0x200);
        cpu.write_reg(Reg::R(1), 0xFFFF);
        cpu.bus.write(0x100, 0xABCD);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x00CD);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x00AB);
    }

    #[test]
    fn test_cpu_strb() {
        // strb r1, [r2 + #0] (0xE940); strb r3, [r2 + #1] (0xEB41)
        let mut cpu = cpu_with(&[0xE940, 0xEB41], 0);
        cpu.write_reg(Reg::R(2), 0x200);
        cpu.write_reg(Reg::R(1), 0x1234);
        cpu.write_reg(Reg::R(3), 0x5678);
        cpu.bus.write(0x100, 0xABCD);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x100), 0xAB34);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x100), 0x7834);
    }

    #[test]
    fn test_cpu_push_frame_layout() {
        // push {r1, r6, cr, pc} (0x7D42) at 0x10 with r7 = 0x200
        let mut cpu = cpu_with(&[0x7D42], 0x10);
        cpu.write_reg(Reg::R(7), 0x200);
        cpu.write_reg(Reg::R(1), 0x1111);
        cpu.write_reg(Reg::R(6), 0x6666);
        cpu.write_reg(Reg::Cr, 0xF000);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x1FF), 0x11); // pc (next instruction)
        assert_eq!(cpu.bus.read(0x1FE), 0xF000); // cr
        assert_eq!(cpu.bus.read(0x1FD), 0x6666); // r6
        assert_eq!(cpu.bus.read(0x1FC), 0x1111); // r1
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x1FC);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x11);
    }

    #[test]
    fn test_cpu_pop_cr_pc() {
        // pop {cr, pc} (0x7500) with r7 = 0x1FE
        let mut cpu = cpu_with(&[0x7500], 0x10);
        cpu.write_reg(Reg::R(7), 0x1FE);
        cpu.bus.write(0x1FE, 0x5000);
        cpu.bus.write(0x1FF, 0x0040);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Cr), 0x5000);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x40);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x200);
    }

    #[test]
    fn test_cpu_push_pop_roundtrip() {
        // push {r1, r2, r3} (0x780E); clobber; pop {r1, r2, r3} (0x700E)
        let mut cpu = cpu_with(&[0x780E, 0x700E], 0x10);
        cpu.write_reg(Reg::R(7), 0x200);
        cpu.write_reg(Reg::R(1), 0x1111);
        cpu.write_reg(Reg::R(2), 0x2222);
        cpu.write_reg(Reg::R(3), 0x3333);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x1FD);
        assert_eq!(cpu.bus.read(0x1FD), 0x1111);
        assert_eq!(cpu.bus.read(0x1FE), 0x2222);
        assert_eq!(cpu.bus.read(0x1FF), 0x3333);
        cpu.write_reg(Reg::R(1), 0);
        cpu.write_reg(Reg::R(2), 0);
        cpu.write_reg(Reg::R(3), 0);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x1111);
        assert_eq!(cpu.read_reg(Reg::R(2)), 0x2222);
        assert_eq!(cpu.read_reg(Reg::R(3)), 0x3333);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x200);
        assert_eq!(cpu.read_reg(Reg::Pc), 0x12);
    }

    #[test]
    fn test_cpu_push_r0_stores_zero() {
        // push {r0} (0x7801)
        let mut cpu = cpu_with(&[0x7801], 0x10);
        cpu.write_reg(Reg::R(7), 0x200);
        cpu.bus.write(0x1FF, 0xFFFF);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0x1FF), 0);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x1FF);
    }

    #[test]
    fn test_cpu_pop_r0_discards() {
        // pop {r0, r1} (0x7003)
        let mut cpu = cpu_with(&[0x7003], 0x10);
        cpu.write_reg(Reg::R(7), 0x100);
        cpu.bus.write(0x100, 0xDEAD);
        cpu.bus.write(0x101, 0x1234);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(0)), 0);
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x1234);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x102);
    }

    #[test]
    fn test_cpu_push_r7_in_list() {
        // push {r6, r7} (0x78C0) with r7 = 0x100: r7 slot holds the pre-push value
        let mut cpu = cpu_with(&[0x78C0], 0x10);
        cpu.write_reg(Reg::R(7), 0x100);
        cpu.write_reg(Reg::R(6), 0x66);
        assert!(cpu.step());
        assert_eq!(cpu.bus.read(0xFF), 0x100);
        assert_eq!(cpu.bus.read(0xFE), 0x66);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0xFE);
    }

    #[test]
    fn test_cpu_pop_r7_in_list() {
        // pop {r1, r7} (0x7082) with r7 = 0x100: the popped value wins over the counter
        let mut cpu = cpu_with(&[0x7082], 0x10);
        cpu.write_reg(Reg::R(7), 0x100);
        cpu.bus.write(0x100, 0x1111);
        cpu.bus.write(0x101, 0x0300);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::R(1)), 0x1111);
        assert_eq!(cpu.read_reg(Reg::R(7)), 0x300);
    }

    #[test]
    fn test_cpu_pop_pc_to_self_halts() {
        // pop {pc} (0x7400) at 0x10 with the saved pc = 0x10
        let mut cpu = cpu_with(&[0x7400], 0x10);
        cpu.write_reg(Reg::R(7), 0x100);
        cpu.bus.write(0x100, 0x10);
        assert!(!cpu.step());
    }

    #[test]
    fn test_cpu_branch() {
        // beq +2 (0x8002) at 0x10 with Z set -> 0x13; then with Z clear -> falls through
        let mut cpu = cpu_with(&[0x8002], 0x10);
        cpu.set_nzcv(false, true, false, false);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Pc), 0x13);

        let mut cpu = cpu_with(&[0x8002], 0x10);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Pc), 0x11);

        // bal -1 (0xBBFF) targets itself
        let mut cpu = cpu_with(&[0xBBFF], 0x10);
        assert!(!cpu.step());
    }

    #[test]
    fn test_cpu_crset_crclr() {
        // crset 0x01 (0xBD01); crclr 0x80 (0xBC80); flags in cr[15:12] ride along untouched
        let mut cpu = cpu_with(&[0xBD01, 0xBC80], 0x10);
        cpu.write_reg(Reg::Cr, 0xA5F0);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Cr), 0xA5F1);
        assert!(cpu.step());
        assert_eq!(cpu.read_reg(Reg::Cr), 0xA571);
        assert_eq!(cpu.get_nzcv(), (true, false, true, false));
        assert_eq!(cpu.read_reg(Reg::Pc), 0x12);
    }

    #[test]
    fn test_cpu_invalid_halts() {
        // addnw pc, r0, #0 is reserved; pc is left pointing past the word
        let mut cpu = cpu_with(&[0x0019], 0x10);
        assert!(!cpu.step());
        assert_eq!(cpu.read_reg(Reg::Pc), 0x11);
    }
}
