use crate::bus::Bus;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    R(u8),
    Pc,
    Lr,
    Sp,
    Cr,
}

impl Reg {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0..=7 => Reg::R(val),
            8 => Reg::Pc,
            9 => Reg::Lr,
            10 => Reg::Sp,
            11 => Reg::Cr,
            _ => Reg::R(0), // Fallback
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Reg::R(n) => n,
            Reg::Pc => 8,
            Reg::Lr => 9,
            Reg::Sp => 10,
            Reg::Cr => 11,
        }
    }
}

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reg::R(n) => write!(f, "r{}", n),
            Reg::Pc => write!(f, "pc"),
            Reg::Lr => write!(f, "lr"),
            Reg::Sp => write!(f, "sp"),
            Reg::Cr => write!(f, "cr"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    Addnw,
    Add,
    Adc,
    Sub,
    Sbc,
    And,
    Or,
    Xor,
    Lsl,
    Lsr,
    Asr,
    Ror,
    Ldr,
    Str,
}

impl fmt::Display for Opcode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Opcode::Addnw => "addnw",
            Opcode::Add => "add",
            Opcode::Adc => "adc",
            Opcode::Sub => "sub",
            Opcode::Sbc => "sbc",
            Opcode::And => "and",
            Opcode::Or => "or",
            Opcode::Xor => "xor",
            Opcode::Lsl => "lsl",
            Opcode::Lsr => "lsr",
            Opcode::Asr => "asr",
            Opcode::Ror => "ror",
            Opcode::Ldr => "ldr",
            Opcode::Str => "str",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BMode {
    Imm(u16),
    Reg(Reg),
}

impl fmt::Display for BMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BMode::Imm(val) => write!(f, "{:#x}", val),
            BMode::Reg(r) => write!(f, "{}", r),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Instruction {
    Alu {
        op: Opcode,
        d: Reg,
        a: Reg,
        b: BMode,
        length: u16,
    },
    Push {
        regs: u16,
        length: u16,
    },
    Pop {
        regs: u16,
        length: u16,
    },
    Branch {
        cond: u8,
        offset: i16,
        length: u16,
    },
    LongBranch {
        l_bit: bool,
        target_reg: Option<Reg>,
        target_imm: Option<u16>,
        length: u16,
    },
    Invalid,
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Instruction::Alu { op, d, a, b, .. } => write!(f, "{} {}, {}, {}", op, d, a, b),
            Instruction::Push { regs, .. } => write!(f, "push {:#05x}", regs),
            Instruction::Pop { regs, .. } => write!(f, "pop {:#05x}", regs),
            Instruction::Branch { cond, offset, .. } => write!(f, "b(cond {}) {:#x}", cond, offset),
            Instruction::LongBranch {
                l_bit,
                target_reg,
                target_imm,
                ..
            } => {
                let l = if *l_bit { "l" } else { "" };
                if let Some(r) = target_reg {
                    write!(f, "b{} {}", l, r)
                } else if let Some(imm) = target_imm {
                    write!(f, "b{} {:#x}", l, imm)
                } else {
                    write!(f, "b{} <invalid>", l)
                }
            }
            Instruction::Invalid => write!(f, "invalid"),
        }
    }
}

pub fn decode(word: u16, bus: &Bus, pc: u16) -> Instruction {
    if word == 0xFFFF {
        return Instruction::Invalid;
    }

    let top5 = word >> 11;

    if top5 >= 0b11000 {
        return Instruction::Invalid;
    }

    if top5 == 0b01110 {
        return Instruction::Pop {
            regs: word & 0x7FF,
            length: 1,
        };
    }
    if top5 == 0b01111 {
        return Instruction::Push {
            regs: word & 0x7FF,
            length: 1,
        };
    }

    if (top5 >> 3) == 0b10 {
        let cond = ((word >> 10) & 0xF) as u8;
        if cond == 0xF {
            let l_bit = ((word >> 9) & 1) == 1;
            let sub_op = (word >> 3) & 0x3F;
            if sub_op == 0 {
                let rrr = word & 0x7;
                if rrr == 0 {
                    let next_word = bus.read(pc.wrapping_add(1));
                    return Instruction::LongBranch {
                        l_bit,
                        target_reg: None,
                        target_imm: Some(next_word),
                        length: 2,
                    };
                } else {
                    return Instruction::LongBranch {
                        l_bit,
                        target_reg: Some(Reg::from_u8(rrr as u8)),
                        target_imm: None,
                        length: 1,
                    };
                }
            } else if sub_op == 1 {
                let rrr = word & 0x7;
                return Instruction::LongBranch {
                    l_bit,
                    target_reg: Some(Reg::from_u8((rrr + 8) as u8)),
                    target_imm: None,
                    length: 1,
                };
            }
            return Instruction::Invalid;
        } else {
            let offset_raw = word & 0x3FF;
            let offset = if offset_raw & 0x200 != 0 {
                (offset_raw | 0xFC00) as i16
            } else {
                offset_raw as i16
            };
            return Instruction::Branch {
                cond,
                offset,
                length: 1,
            };
        }
    }

    let op = match top5 {
        0b00000 => Opcode::Addnw,
        0b00001 => Opcode::Add,
        0b00010 => Opcode::Adc,
        0b00011 => Opcode::Sub,
        0b00100 => Opcode::Sbc,
        0b00101 => Opcode::And,
        0b00110 => Opcode::Or,
        0b00111 => Opcode::Xor,
        0b01000 => Opcode::Lsl,
        0b01001 => Opcode::Lsr,
        0b01010 => Opcode::Asr,
        0b01011 => Opcode::Ror,
        0b01100 => Opcode::Ldr,
        0b01101 => Opcode::Str,
        _ => return Instruction::Invalid,
    };

    let mut d_reg_num = ((word >> 8) & 0x7) as u8;
    let mut a_reg_num = ((word >> 5) & 0x7) as u8;

    let b_mode_bits = word & 0x1F;
    let b_mode;
    let mut length = 1;

    if (b_mode_bits >> 4) == 0 {
        let val = b_mode_bits & 0xF;
        let is_shift = top5 >= 0b01000 && top5 <= 0b01011;
        let imm = if !is_shift && (val & 0x8) != 0 {
            val | 0xFFF0
        } else {
            val
        };
        b_mode = BMode::Imm(imm);
    } else if (b_mode_bits >> 3) == 0b10 {
        b_mode = BMode::Reg(Reg::from_u8((b_mode_bits & 0x7) as u8));
    } else if (b_mode_bits >> 3) == 0b11 {
        let i = (b_mode_bits >> 2) & 1;
        let d = (b_mode_bits >> 1) & 1;
        let a = b_mode_bits & 1;

        if d == 1 {
            d_reg_num += 8;
        }
        if a == 1 {
            a_reg_num += 8;
        }

        if i == 1 {
            let next_word = bus.read(pc.wrapping_add(1));
            b_mode = BMode::Imm(next_word);
            length = 2;
        } else {
            b_mode = BMode::Imm(0);
        }
    } else {
        return Instruction::Invalid;
    }

    Instruction::Alu {
        op,
        d: Reg::from_u8(d_reg_num),
        a: Reg::from_u8(a_reg_num),
        b: b_mode,
        length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_alu() {
        let bus = Bus::new(false);
        // mov r1, 5 -> addnw r1, r0, 5 -> 0x0105 (op=0, d=1, a=0, b_mode=5(imm))
        let inst = decode(0x0105, &bus, 0);
        match inst {
            Instruction::Alu { op, d, a, b, length } => {
                assert_eq!(op, Opcode::Addnw);
                assert_eq!(d, Reg::R(1));
                assert_eq!(a, Reg::R(0));
                assert_eq!(b, BMode::Imm(5));
                assert_eq!(length, 1);
            }
            _ => panic!("Expected Alu instruction"),
        }
    }

    #[test]
    fn test_decode_branch() {
        let bus = Bus::new(false);
        // b(eq) 0x2 -> eq is cond 0 -> top5=10000, cond=0, offset=2 -> 0x8002
        let inst = decode(0x8002, &bus, 0);
        match inst {
            Instruction::Branch { cond, offset, length } => {
                assert_eq!(cond, 0);
                assert_eq!(offset, 2);
                assert_eq!(length, 1);
            }
            _ => panic!("Expected Branch instruction"),
        }
    }
}

