use crate::bus::Bus;
use crate::decode::{BMode, Instruction, Opcode, Reg, decode};

pub struct Cpu {
    pub regs: [u16; 12], // r0-r7, pc, lr, sp, cr
    pub bus: Bus,
    pub trace_inst: bool,
    pub trace_regs: bool,
}

impl Cpu {
    pub fn new(bus: Bus, trace_inst: bool, trace_regs: bool) -> Self {
        Self {
            regs: [0; 12],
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
        println!("pc: {:04x} lr: {:04x} sp: {:04x} cr: {:04x} [{}]",
            self.regs[8], self.regs[9], self.regs[10], self.regs[11], flags);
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

    fn push_pop_reg(bit: u8) -> Reg {
        match bit {
            0..=6 => Reg::from_u8(bit + 1),
            7 => Reg::Cr,
            8 => Reg::Sp,
            9 => Reg::Lr,
            10 => Reg::Pc,
            _ => unreachable!(),
        }
    }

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

        let length = match &inst {
            Instruction::Alu { length, .. } => *length,
            Instruction::Push { length, .. } => *length,
            Instruction::Pop { length, .. } => *length,
            Instruction::Branch { length, .. } => *length,
            Instruction::LongBranch { length, .. } => *length,
            Instruction::Invalid => 1,
        };
        let next_pc = current_pc.wrapping_add(length);
        self.write_reg(Reg::Pc, next_pc);

        match inst {
            Instruction::Invalid => {
                println!(
                    "Invalid instruction {:#06x} at PC {:#06x}. Halting.",
                    word, current_pc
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
            Instruction::LongBranch {
                l_bit,
                target_reg,
                target_imm,
                ..
            } => {
                if l_bit {
                    self.write_reg(Reg::Lr, next_pc);
                }

                let target = if let Some(r) = target_reg {
                    self.read_reg(r)
                } else if let Some(imm) = target_imm {
                    next_pc.wrapping_add(imm)
                } else {
                    unreachable!()
                };

                if target == current_pc {
                    println!("Branch to self at PC {:#06x}. Halting.", current_pc);
                    return false;
                }
                self.write_reg(Reg::Pc, target);
            }
            Instruction::Push { regs, .. } => {
                let mut sp = self.read_reg(Reg::Sp);
                let original_sp = sp;
                for bit in (0..=10).rev() {
                    if (regs & (1 << bit)) != 0 {
                        sp = sp.wrapping_sub(1);
                        let val = if bit == 8 {
                            original_sp
                        } else {
                            self.read_reg(Self::push_pop_reg(bit))
                        };
                        self.bus.write(sp, val);
                    }
                }
                self.write_reg(Reg::Sp, sp);
            }
            Instruction::Pop { regs, .. } => {
                let mut sp = self.read_reg(Reg::Sp);
                let mut pop_pc = next_pc;
                for bit in 0..=10 {
                    if (regs & (1 << bit)) != 0 {
                        let val = self.bus.read(sp);
                        sp = sp.wrapping_add(1);
                        if bit == 10 {
                            pop_pc = val;
                        } else {
                            self.write_reg(Self::push_pop_reg(bit), val);
                        }
                    }
                }
                if (regs & (1 << 8)) == 0 {
                    self.write_reg(Reg::Sp, sp);
                }

                if pop_pc == current_pc {
                    println!(
                        "Branch to self (pop pc) at PC {:#06x}. Halting.",
                        current_pc
                    );
                    return false;
                }
                self.write_reg(Reg::Pc, pop_pc);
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
                    Opcode::Ldr => {
                        let addr = a_val.wrapping_add(b_val);
                        d_val = self.bus.read(addr);
                    }
                    Opcode::Str => {
                        let addr = a_val.wrapping_add(b_val);
                        self.bus.write(addr, self.read_reg(d));
                        writeback = false;
                    }
                }

                if writeback {
                    self.write_reg(d, d_val);
                }

                if op != Opcode::Addnw && op != Opcode::Ldr && op != Opcode::Str {
                    self.set_nzcv(n, z, c, v);
                }

                if d == Reg::Pc && self.read_reg(Reg::Pc) == current_pc {
                    println!(
                        "Branch to self at PC {:#06x} (ALU to PC). Halting.",
                        current_pc
                    );
                    return false;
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

    #[test]
    fn test_cpu_add_sets_flags() {
        let mut bus = Bus::new(false);
        // add r1, r2, r3 -> r2=0xFFFF, r3=0x0001 -> r1=0, Z=1, C=1, N=0, V=0
        // instruction: add r1, r2, r3 (op=1, d=1, a=2, b=r3 -> b_mode=011000) -> 0x0948 (let's use hand-assembled hex)
        // Actually, it's easier to just put the instructions in memory and let the CPU run.

        // mov r2, 0xFFFF -> addnw r2, r0, -1 -> top5=00000, d=2, a=0, b_mode=15 (imm=0xFFFF for addnw?)
        // wait, b_mode=1000 -> imm=-8?
        // Let's just directly write registers and run an `add` instruction.

        // add r1, r2, r3 -> op=1 (Add), d=1, a=2, b=r3
        // top5 = 00001, d=001, a=010, b_mode = 10011 (reg 3)
        // word = (1 << 11) | (1 << 8) | (2 << 5) | (0x13) = 0x0800 | 0x0100 | 0x0040 | 0x0013 = 0x0953

        bus.write(0, 0x0953); // add r1, r2, r3
        bus.write(1, 0xFFFF); // invalid to halt

        let mut cpu = Cpu::new(bus, false, false);
        cpu.write_reg(Reg::R(2), 0xFFFF);
        cpu.write_reg(Reg::R(3), 0x0001);
        cpu.write_reg(Reg::Pc, 0);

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
        let mut bus = Bus::new(false);
        // ror r1, r2, r3 -> top5 = 01011, d=001, a=010, b_mode = 10011 (reg 3)
        // word = (0x0B << 11) | (1 << 8) | (2 << 5) | 0x13 = 0x5953
        bus.write(0, 0x5953);
        bus.write(1, 0xFFFF); // invalid to halt

        let mut cpu = Cpu::new(bus, false, false);
        cpu.write_reg(Reg::R(2), a);
        cpu.write_reg(Reg::R(3), b);
        cpu.set_nzcv(false, false, c_in, v_in);
        cpu.write_reg(Reg::Pc, 0);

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
}

