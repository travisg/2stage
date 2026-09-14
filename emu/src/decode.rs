use crate::bus::Bus;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    R(u8),
    Pc,
    Cr,
}

impl Reg {
    /// Register-file index: r0-r7 at 0-7, pc at 8, cr at 9.
    pub fn to_u8(self) -> u8 {
        match self {
            Reg::R(n) => n,
            Reg::Pc => 8,
            Reg::Cr => 9,
        }
    }

    /// Special register named by a 3 bit D/A field under the 110is escape:
    /// pc = 0, cr = 3. Indices 1, 2, 4-7 are unimplemented and decode as Invalid.
    pub fn special(idx: u8) -> Option<Self> {
        match idx {
            0 => Some(Reg::Pc),
            3 => Some(Reg::Cr),
            _ => None,
        }
    }
}

impl fmt::Display for Reg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reg::R(n) => write!(f, "r{}", n),
            Reg::Pc => write!(f, "pc"),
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
    Jal,
    Ldr,
    Str,
    Ldrb,
    Strb,
}

impl Opcode {
    /// Memory ops take d as the data register and a + b as the address.
    pub fn is_mem(self) -> bool {
        matches!(self, Opcode::Ldr | Opcode::Str | Opcode::Ldrb | Opcode::Strb)
    }

    /// Ops that write NZCV (addnw, jal and the memory ops leave cr alone).
    pub fn sets_flags(self) -> bool {
        !matches!(self, Opcode::Addnw | Opcode::Jal) && !self.is_mem()
    }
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
            Opcode::Jal => "jal",
            Opcode::Ldr => "ldr",
            Opcode::Str => "str",
            Opcode::Ldrb => "ldrb",
            Opcode::Strb => "strb",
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

pub const COND_NAMES: [&str; 16] = [
    "eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv",
];

#[derive(Debug, Clone)]
pub enum Instruction {
    /// alu format: alu ops, jal d, a, b and the general ldr/str/ldrb/strb forms.
    Alu {
        op: Opcode,
        d: Reg,
        a: Reg,
        b: BMode,
        length: u16,
    },
    /// jal #simm11: r6 <- next_pc, pc <- next_pc + offset.
    JalShort {
        offset: i16,
        length: u16,
    },
    /// ldr/str d, [base + #imm7] with base r7 or pc.
    MemImm7 {
        op: Opcode,
        d: Reg,
        base: Reg,
        offset: u16,
        length: u16,
    },
    /// regs holds the raw list: bits 7:0 = r7..r0, bit 8 = cr, bit 10 = pc.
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
    /// crset (set = true) / crclr: cr[7:0] |= mask or &= !mask, cr[15:8] untouched.
    CrMask {
        set: bool,
        mask: u8,
        length: u16,
    },
    Invalid(&'static str),
}

impl Instruction {
    pub fn length(&self) -> u16 {
        match self {
            Instruction::Alu { length, .. } => *length,
            Instruction::JalShort { length, .. } => *length,
            Instruction::MemImm7 { length, .. } => *length,
            Instruction::Push { length, .. } => *length,
            Instruction::Pop { length, .. } => *length,
            Instruction::Branch { length, .. } => *length,
            Instruction::CrMask { length, .. } => *length,
            Instruction::Invalid(_) => 1,
        }
    }
}

/// push/pop list bit -> register. Bit 9 is reserved and never set in a decoded list.
pub fn push_pop_reg(bit: u8) -> Reg {
    match bit {
        0..=7 => Reg::R(bit),
        8 => Reg::Cr,
        10 => Reg::Pc,
        _ => unreachable!(),
    }
}

fn fmt_reglist(f: &mut fmt::Formatter<'_>, regs: u16) -> fmt::Result {
    write!(f, "{{")?;
    let mut first = true;
    for bit in [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 10] {
        if regs & (1 << bit) != 0 {
            if !first {
                write!(f, ", ")?;
            }
            first = false;
            write!(f, "{}", push_pop_reg(bit))?;
        }
    }
    write!(f, "}}")
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Instruction::Alu { op, d, a, b, .. } if op.is_mem() => {
                write!(f, "{} {}, [{} + {}]", op, d, a, b)
            }
            Instruction::Alu { op, d, a, b, .. } => write!(f, "{} {}, {}, {}", op, d, a, b),
            Instruction::JalShort { offset, .. } => write!(f, "jal {:#x}", offset),
            Instruction::MemImm7 {
                op, d, base, offset, ..
            } => write!(f, "{} {}, [{} + {:#x}]", op, d, base, offset),
            Instruction::Push { regs, .. } => {
                write!(f, "push ")?;
                fmt_reglist(f, *regs)
            }
            Instruction::Pop { regs, .. } => {
                write!(f, "pop ")?;
                fmt_reglist(f, *regs)
            }
            Instruction::Branch { cond, offset, .. } => {
                write!(f, "b{} {:#x}", COND_NAMES[*cond as usize], offset)
            }
            Instruction::CrMask { set, mask, .. } => {
                write!(f, "{} {:#04x}", if *set { "crset" } else { "crclr" }, mask)
            }
            Instruction::Invalid(reason) => write!(f, "invalid ({})", reason),
        }
    }
}

fn sext(val: u16, bits: u32) -> i16 {
    ((val << (16 - bits)) as i16) >> (16 - bits)
}

pub fn decode(word: u16, bus: &Bus, pc: u16) -> Instruction {
    let top5 = word >> 11;

    match top5 {
        0b01101 => {
            return Instruction::JalShort {
                offset: sext(word & 0x7FF, 11),
                length: 1,
            };
        }
        0b01110 | 0b01111 => {
            let regs = word & 0x7FF;
            if regs & (1 << 9) != 0 {
                return Instruction::Invalid("push/pop bit 9 is reserved");
            }
            return if top5 == 0b01110 {
                Instruction::Pop { regs, length: 1 }
            } else {
                Instruction::Push { regs, length: 1 }
            };
        }
        0b10000..=0b10111 => {
            let cond = ((word >> 10) & 0xF) as u8;
            if cond == 0xF {
                // 10 1111 0 s mmmmmmmm: crset (s = 1) / crclr (s = 0)
                if word & (1 << 9) != 0 {
                    return Instruction::Invalid("10 1111 1 block is reserved");
                }
                return Instruction::CrMask {
                    set: word & (1 << 8) != 0,
                    mask: (word & 0xFF) as u8,
                    length: 1,
                };
            }
            return Instruction::Branch {
                cond,
                offset: sext(word & 0x3FF, 10),
                length: 1,
            };
        }
        0b11001 | 0b11011 => {
            let op = if top5 == 0b11001 { Opcode::Ldr } else { Opcode::Str };
            let base = if word & 0x80 != 0 { Reg::Pc } else { Reg::R(7) };
            return Instruction::MemImm7 {
                op,
                d: Reg::R(((word >> 8) & 0x7) as u8),
                base,
                offset: word & 0x7F,
                length: 1,
            };
        }
        _ => {}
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
        0b01100 => Opcode::Jal,
        0b11000 => Opcode::Ldr,
        0b11010 => Opcode::Str,
        0b11100 => Opcode::Ldrb,
        0b11101 => Opcode::Strb,
        _ => return Instruction::Invalid("reserved opcode"),
    };

    let d_field = ((word >> 8) & 0x7) as u8;
    let a_field = ((word >> 5) & 0x7) as u8;
    let mut d = Reg::R(d_field);
    let mut a = Reg::R(a_field);

    let b_bits = word & 0x1F;
    let mut length = 1;
    let mut imm16 = || {
        length = 2;
        BMode::Imm(bus.read(pc.wrapping_add(1)))
    };

    let b = if b_bits & 0x10 == 0 {
        // 0XXXX: imm4, signed except for the shifts
        let val = b_bits & 0xF;
        let is_shift = matches!(op, Opcode::Lsl | Opcode::Lsr | Opcode::Asr | Opcode::Ror);
        BMode::Imm(if is_shift { val } else { sext(val, 4) as u16 })
    } else if b_bits == 0b10000 {
        // 10000: imm16 in the next word
        imm16()
    } else if b_bits & 0x18 == 0x10 {
        // 10BBB: register
        BMode::Reg(Reg::R((b_bits & 0x7) as u8))
    } else if b_bits & 0x1C == 0x18 {
        // 110is: special register in A (s = 0) or D (s = 1)
        let i = b_bits & 0x2 != 0;
        let s = b_bits & 0x1 != 0;
        if s {
            // Only addnw (msr) may write a special register, and pc is never a
            // data-write target.
            if op != Opcode::Addnw {
                return Instruction::Invalid("special d is only valid for addnw");
            }
            d = match Reg::special(d_field) {
                Some(Reg::Pc) => return Instruction::Invalid("pc as special d is reserved"),
                Some(r) => r,
                None => return Instruction::Invalid("unimplemented special register"),
            };
        } else {
            a = match Reg::special(a_field) {
                Some(r) => r,
                None => return Instruction::Invalid("unimplemented special register"),
            };
        }
        if i { imm16() } else { BMode::Imm(0) }
    } else {
        return Instruction::Invalid("b mode 111xx is reserved");
    };

    Instruction::Alu {
        op,
        d,
        a,
        b,
        length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alu(inst: Instruction) -> (Opcode, Reg, Reg, BMode, u16) {
        match inst {
            Instruction::Alu { op, d, a, b, length } => (op, d, a, b, length),
            other => panic!("Expected Alu instruction, got {:?}", other),
        }
    }

    fn is_invalid(inst: Instruction) -> bool {
        matches!(inst, Instruction::Invalid(_))
    }

    #[test]
    fn test_decode_alu() {
        let bus = Bus::new(false);
        // mov r1, 5 -> addnw r1, r0, 5 -> 0x0105 (op=0, d=1, a=0, b_mode=5(imm))
        let inst = decode(0x0105, &bus, 0);
        assert_eq!(alu(inst), (Opcode::Addnw, Reg::R(1), Reg::R(0), BMode::Imm(5), 1));
    }

    #[test]
    fn test_decode_imm4_sign() {
        let bus = Bus::new(false);
        // addnw r1, r0, #-1 -> b = 0b01111
        assert_eq!(alu(decode(0x010F, &bus, 0)).3, BMode::Imm(0xFFFF));
        // lsl r1, r0, #15 -> shifts use unsigned imm4: 0x4000 | 0x0100 | 0x000F
        assert_eq!(alu(decode(0x410F, &bus, 0)).3, BMode::Imm(15));
    }

    #[test]
    fn test_decode_reg_mode() {
        let bus = Bus::new(false);
        // add r1, r2, r3 -> 0x0953
        assert_eq!(alu(decode(0x0953, &bus, 0)), (Opcode::Add, Reg::R(1), Reg::R(2), BMode::Reg(Reg::R(3)), 1));
    }

    #[test]
    fn test_decode_imm16_mode() {
        let mut bus = Bus::new(false);
        // addnw r1, r2, #0x1234 -> d=1, a=2, b=10000 -> 0x0150, next word 0x1234
        bus.write(0x10, 0x0150);
        bus.write(0x11, 0x1234);
        let inst = decode(0x0150, &bus, 0x10);
        assert_eq!(alu(inst), (Opcode::Addnw, Reg::R(1), Reg::R(2), BMode::Imm(0x1234), 2));
    }

    #[test]
    fn test_decode_special_a() {
        let mut bus = Bus::new(false);
        // addnw r1, cr, #0 -> d=1, a=3, b=11000 -> 0x0178 (mrs r1, cr)
        assert_eq!(alu(decode(0x0178, &bus, 0)), (Opcode::Addnw, Reg::R(1), Reg::Cr, BMode::Imm(0), 1));
        // addnw r1, pc, #imm16 -> d=1, a=0, b=11010 -> 0x011A (adr)
        bus.write(0x20, 0x011A);
        bus.write(0x21, 0x0010);
        assert_eq!(alu(decode(0x011A, &bus, 0x20)), (Opcode::Addnw, Reg::R(1), Reg::Pc, BMode::Imm(0x10), 2));
        // add r1, pc, #0 -> any alu op may read a special a
        assert_eq!(alu(decode(0x0918, &bus, 0)).2, Reg::Pc);
    }

    #[test]
    fn test_decode_special_d() {
        let mut bus = Bus::new(false);
        // addnw cr, r2, #0 -> d=3, a=2, b=11001 -> 0x0359 (msr cr, r2)
        assert_eq!(alu(decode(0x0359, &bus, 0)), (Opcode::Addnw, Reg::Cr, Reg::R(2), BMode::Imm(0), 1));
        // addnw cr, r0, #imm16 -> d=3, a=0, b=11011 -> 0x031B
        bus.write(0x20, 0x031B);
        bus.write(0x21, 0x1000);
        assert_eq!(alu(decode(0x031B, &bus, 0x20)), (Opcode::Addnw, Reg::Cr, Reg::R(0), BMode::Imm(0x1000), 2));
    }

    #[test]
    fn test_decode_special_reserved() {
        let bus = Bus::new(false);
        // addnw pc, r0, #0 -> s=1, D=0: pc as data-write target
        assert!(is_invalid(decode(0x0019, &bus, 0)));
        // add cr, r2, #0 -> s=1 with a flag-setting op
        assert!(is_invalid(decode(0x0B59, &bus, 0)));
        // addnw r1, <special 1>, #0 -> unimplemented special reg
        assert!(is_invalid(decode(0x0138, &bus, 0)));
        // addnw <special 1>, r0, #0
        assert!(is_invalid(decode(0x0119, &bus, 0)));
        // b mode 111xx
        assert!(is_invalid(decode(0x001C, &bus, 0)));
        assert!(is_invalid(decode(0x001F, &bus, 0)));
    }

    #[test]
    fn test_decode_jal() {
        let mut bus = Bus::new(false);
        // jal r6, r1, #0 -> 0x6000 | 6<<8 | 1<<5 | 0 = 0x6620
        assert_eq!(alu(decode(0x6620, &bus, 0)), (Opcode::Jal, Reg::R(6), Reg::R(1), BMode::Imm(0), 1));
        // jal r6, pc, #imm16 -> 0x6000 | 6<<8 | 0<<5 | 11010 = 0x661A
        bus.write(0x30, 0x661A);
        bus.write(0x31, 0x0100);
        assert_eq!(alu(decode(0x661A, &bus, 0x30)), (Opcode::Jal, Reg::R(6), Reg::Pc, BMode::Imm(0x100), 2));
        // jal r0, r1, #-2 -> plain jump, signed imm4: 0x6000 | 1<<5 | 0b01110 = 0x602E
        assert_eq!(alu(decode(0x602E, &bus, 0)), (Opcode::Jal, Reg::R(0), Reg::R(1), BMode::Imm(0xFFFE), 1));
        // jal cr, r2, #0 -> special d reserved for jal
        assert!(is_invalid(decode(0x6359, &bus, 0)));
    }

    #[test]
    fn test_decode_jal_short() {
        let bus = Bus::new(false);
        match decode(0x6805, &bus, 0) {
            Instruction::JalShort { offset, length } => {
                assert_eq!(offset, 5);
                assert_eq!(length, 1);
            }
            other => panic!("Expected JalShort, got {:?}", other),
        }
        // offset -2 -> 0x7FE
        match decode(0x6FFE, &bus, 0) {
            Instruction::JalShort { offset, .. } => assert_eq!(offset, -2),
            other => panic!("Expected JalShort, got {:?}", other),
        }
        // most negative: 0x400 -> -1024
        match decode(0x6C00, &bus, 0) {
            Instruction::JalShort { offset, .. } => assert_eq!(offset, -1024),
            other => panic!("Expected JalShort, got {:?}", other),
        }
    }

    #[test]
    fn test_decode_mem_general() {
        let bus = Bus::new(false);
        // ldr r1, [r2 + r3] -> 0xC000 | 1<<8 | 2<<5 | 10011 = 0xC153
        assert_eq!(alu(decode(0xC153, &bus, 0)), (Opcode::Ldr, Reg::R(1), Reg::R(2), BMode::Reg(Reg::R(3)), 1));
        assert_eq!(alu(decode(0xD153, &bus, 0)).0, Opcode::Str);
        assert_eq!(alu(decode(0xE153, &bus, 0)).0, Opcode::Ldrb);
        assert_eq!(alu(decode(0xE953, &bus, 0)).0, Opcode::Strb);
        // ldr r1, [pc + #0] -> special a is fine: 0xC000 | 1<<8 | 11000 = 0xC118
        assert_eq!(alu(decode(0xC118, &bus, 0)).2, Reg::Pc);
        // ldr cr, [r2 + #0] -> special d reserved in memory forms
        assert!(is_invalid(decode(0xC359, &bus, 0)));
        assert!(is_invalid(decode(0xD359, &bus, 0)));
        assert!(is_invalid(decode(0xE359, &bus, 0)));
        assert!(is_invalid(decode(0xEB59, &bus, 0)));
    }

    #[test]
    fn test_decode_mem_imm7() {
        let bus = Bus::new(false);
        let check = |word: u16, op: Opcode, base: Reg, off: u16| match decode(word, &bus, 0) {
            Instruction::MemImm7 { op: o, d, base: b, offset, length } => {
                assert_eq!(o, op);
                assert_eq!(d, Reg::R(1));
                assert_eq!(b, base);
                assert_eq!(offset, off);
                assert_eq!(length, 1);
            }
            other => panic!("Expected MemImm7, got {:?}", other),
        };
        // ldr r1, [r7 + 3]  -> 0xC800 | 1<<8 | 0<<7 | 3 = 0xC903
        check(0xC903, Opcode::Ldr, Reg::R(7), 3);
        // ldr r1, [pc + 3]  -> S=1 -> 0xC983
        check(0xC983, Opcode::Ldr, Reg::Pc, 3);
        // str r1, [r7 + 127] -> 0xD800 | 1<<8 | 0x7F = 0xD97F
        check(0xD97F, Opcode::Str, Reg::R(7), 127);
        // str r1, [pc + 0] -> 0xD980
        check(0xD980, Opcode::Str, Reg::Pc, 0);
    }

    #[test]
    fn test_decode_push_pop() {
        let bus = Bus::new(false);
        // push {r1, r6, cr, pc} -> 0x7800 | 1<<10 | 1<<8 | 1<<6 | 1<<1 = 0x7D42
        match decode(0x7D42, &bus, 0) {
            Instruction::Push { regs, length } => {
                assert_eq!(regs, 0x542);
                assert_eq!(length, 1);
            }
            other => panic!("Expected Push, got {:?}", other),
        }
        match decode(0x7001, &bus, 0) {
            Instruction::Pop { regs, .. } => assert_eq!(regs, 0x001),
            other => panic!("Expected Pop, got {:?}", other),
        }
        // bit 9 reserved
        assert!(is_invalid(decode(0x7A00, &bus, 0)));
        assert!(is_invalid(decode(0x7200, &bus, 0)));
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
        // bal -1 -> cond 1110, offset 0x3FF -> 0xBBFF
        match decode(0xBBFF, &bus, 0) {
            Instruction::Branch { cond, offset, .. } => {
                assert_eq!(cond, 0xE);
                assert_eq!(offset, -1);
            }
            _ => panic!("Expected Branch instruction"),
        }
    }

    #[test]
    fn test_decode_crset_crclr() {
        let bus = Bus::new(false);
        match decode(0xBD01, &bus, 0) {
            Instruction::CrMask { set, mask, length } => {
                assert!(set);
                assert_eq!(mask, 1);
                assert_eq!(length, 1);
            }
            other => panic!("Expected CrMask, got {:?}", other),
        }
        match decode(0xBC80, &bus, 0) {
            Instruction::CrMask { set, mask, .. } => {
                assert!(!set);
                assert_eq!(mask, 0x80);
            }
            other => panic!("Expected CrMask, got {:?}", other),
        }
        assert_eq!(decode(0xBD01, &bus, 0).to_string(), "crset 0x01");
        assert_eq!(decode(0xBC80, &bus, 0).to_string(), "crclr 0x80");
    }

    #[test]
    fn test_decode_reserved_blocks() {
        let bus = Bus::new(false);
        assert!(is_invalid(decode(0xBE00, &bus, 0))); // 10 1111 1
        assert!(is_invalid(decode(0xBFFF, &bus, 0)));
        assert!(is_invalid(decode(0xF000, &bus, 0))); // 11110
        assert!(is_invalid(decode(0xF800, &bus, 0))); // 11111
        assert!(is_invalid(decode(0xFFFF, &bus, 0)));
    }

    #[test]
    fn test_display() {
        let mut bus = Bus::new(false);
        assert_eq!(decode(0xC903, &bus, 0).to_string(), "ldr r1, [r7 + 0x3]");
        assert_eq!(decode(0xC983, &bus, 0).to_string(), "ldr r1, [pc + 0x3]");
        assert_eq!(decode(0xC153, &bus, 0).to_string(), "ldr r1, [r2 + r3]");
        assert_eq!(decode(0x6620, &bus, 0).to_string(), "jal r6, r1, 0x0");
        assert_eq!(decode(0x6805, &bus, 0).to_string(), "jal 0x5");
        assert_eq!(decode(0x7D42, &bus, 0).to_string(), "push {r1, r6, cr, pc}");
        assert_eq!(decode(0x7001, &bus, 0).to_string(), "pop {r0}");
        assert_eq!(decode(0x0178, &bus, 0).to_string(), "addnw r1, cr, 0x0");
        assert_eq!(decode(0x0359, &bus, 0).to_string(), "addnw cr, r2, 0x0");
        assert_eq!(decode(0x8002, &bus, 0).to_string(), "beq 0x2");
        bus.write(1, 0x1234);
        assert_eq!(decode(0x0150, &bus, 0).to_string(), "addnw r1, r2, 0x1234");
    }
}
