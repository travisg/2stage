use crate::isa::{
    AType, Arg, Expr, IFormat, IFormatFlag, IType, Instruction, OP_JAL, OP_JAL_SHORT, Reg, Stmt,
};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;

// How an instruction's words are patched once the target expression is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixupType {
    None,
    Abs16,     // op2 = target
    PcRel16,   // op2 = target - (addr + 2)
    PcRel7,    // op[6:0] = target - (addr + 1), 0..=127 (ldr/str [pc + #imm7])
    Branch10,  // op[9:0] = target - (addr + 1), -512..=511 (b<cond>)
    Jal11,     // op[10:0] = target - (addr + 1), -1024..=1023 (jal #simm11)
    DataAbs16, // data[0] = target (.word sym)
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub addr: u16,
    pub resolved: bool,
}

#[derive(Debug, Clone)]
pub enum OutputData {
    Instruction {
        addr: u16,
        length: u16,
        string: String,
        op: u16,
        op2: u16,
        fixup_type: FixupType,
        fixup_expr: Option<Expr>,
    },
    Data {
        addr: u16,
        length: u16,
        string: String,
        data: Vec<u16>,
        fixup_type: FixupType,
        fixup_sym: Option<String>,
    },
}

impl OutputData {
    pub fn addr(&self) -> u16 {
        match self {
            OutputData::Instruction { addr, .. } => *addr,
            OutputData::Data { addr, .. } => *addr,
        }
    }
    pub fn length(&self) -> u16 {
        match self {
            OutputData::Instruction { length, .. } => *length,
            OutputData::Data { length, .. } => *length,
        }
    }
}

// Encoded instruction words plus the fixup that patches them once symbols resolve.
struct Encoding {
    op: u16,
    op2: u16,
    length: u16,
    fixup_type: FixupType,
    fixup_expr: Option<Expr>,
    // a short form that has a long form to fall back to
    relaxable: bool,
}

impl Encoding {
    fn word(op: u16) -> Self {
        Self {
            op,
            op2: 0,
            length: 1,
            fixup_type: FixupType::None,
            fixup_expr: None,
            relaxable: false,
        }
    }

    fn words(op: u16, op2: u16) -> Self {
        Self {
            op,
            op2,
            length: 2,
            fixup_type: FixupType::None,
            fixup_expr: None,
            relaxable: false,
        }
    }

    fn fixup(op: u16, length: u16, fixup_type: FixupType, expr: &Expr) -> Self {
        Self {
            op,
            op2: 0,
            length,
            fixup_type,
            fixup_expr: Some(expr.clone()),
            relaxable: false,
        }
    }

    fn relaxable(mut self) -> Self {
        self.relaxable = true;
        self
    }
}

fn fits_signed(val: i32, bits: u32) -> bool {
    let lim = 1 << (bits - 1);
    (-lim..lim).contains(&val)
}

// Whether a pc-relative offset fits the field of a one word form.
fn short_fits(fixup_type: FixupType, offset: i32) -> bool {
    match fixup_type {
        FixupType::PcRel7 => (0..=127).contains(&offset),
        FixupType::Branch10 => fits_signed(offset, 10),
        FixupType::Jal11 => fits_signed(offset, 11),
        _ => true,
    }
}

pub struct Codegen {
    pub cur_addr: u16,
    pub output: Vec<OutputData>,
    pub symbols: HashMap<String, Symbol>,
    pub verbose: bool,
    // Relaxation: statements (by index) that must take the long form, the statement
    // being encoded, and each short form that could still lengthen as
    // (output index, statement index).
    long_stmts: HashSet<usize>,
    cur_stmt: usize,
    relaxable: Vec<(usize, usize)>,
}

impl Codegen {
    pub fn new(verbose: bool) -> Self {
        Self {
            cur_addr: 0,
            output: Vec::new(),
            symbols: HashMap::new(),
            verbose,
            long_stmts: HashSet::new(),
            cur_stmt: 0,
            relaxable: Vec::new(),
        }
    }

    pub fn eval_expr(&self, expr: &Expr) -> Result<i32, String> {
        Self::eval_expr_with_symbols(&self.symbols, expr)
    }

    fn expr_has_symbol(expr: &Expr) -> bool {
        match expr {
            Expr::Num(_) => false,
            Expr::Sym(_) => true,
            Expr::Add(l, r)
            | Expr::Sub(l, r)
            | Expr::Mul(l, r)
            | Expr::Div(l, r)
            | Expr::Shl(l, r)
            | Expr::Shr(l, r)
            | Expr::And(l, r)
            | Expr::Or(l, r)
            | Expr::Xor(l, r) => Self::expr_has_symbol(l) || Self::expr_has_symbol(r),
            Expr::Neg(v) | Expr::Not(v) => Self::expr_has_symbol(v),
        }
    }

    fn eval_expr_with_symbols(
        symbols: &HashMap<String, Symbol>,
        expr: &Expr,
    ) -> Result<i32, String> {
        match expr {
            Expr::Num(n) => Ok(*n),
            Expr::Sym(sym) => {
                if let Some(s) = symbols.get(sym) {
                    if s.resolved {
                        Ok(s.addr as i32)
                    } else {
                        Err(format!("Symbol '{}' not resolved yet", sym))
                    }
                } else {
                    Err(format!("Symbol '{}' not found", sym))
                }
            }
            Expr::Add(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? + Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Sub(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? - Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Mul(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? * Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Div(l, r) => {
                let denom = Self::eval_expr_with_symbols(symbols, r)?;
                if denom == 0 {
                    Err("Divide by zero".to_string())
                } else {
                    Ok(Self::eval_expr_with_symbols(symbols, l)? / denom)
                }
            }
            Expr::Shl(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? << Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Shr(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? >> Self::eval_expr_with_symbols(symbols, r)?),
            Expr::And(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? & Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Or(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? | Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Xor(l, r) => Ok(Self::eval_expr_with_symbols(symbols, l)? ^ Self::eval_expr_with_symbols(symbols, r)?),
            Expr::Neg(v) => Ok(-Self::eval_expr_with_symbols(symbols, v)?),
            Expr::Not(v) => Ok(!Self::eval_expr_with_symbols(symbols, v)?),
        }
    }

    fn arg_to_string(&self, arg: &Arg) -> String {
        match arg {
            Arg::Reg(r) => r.name(),
            Arg::Expr(e) => {
                // Preserve symbol names in comments (Python assembler behavior).
                if let Expr::Sym(s) = e {
                    return s.clone();
                }
                if let Ok(v) = self.eval_expr(e) {
                    format!("{:#x}", v)
                } else {
                    format!("{:?}", e)
                }
            }
            Arg::String(s) => format!("\"{}\"", s.escape_ascii()),
        }
    }

    fn ins_to_string(&self, ins: &Instruction, op: &IFormat) -> String {
        if ins.args.is_empty() {
            ins.name.clone()
        } else {
            let args_str = ins
                .args
                .iter()
                .map(|a| self.arg_to_string(a))
                .collect::<Vec<_>>()
                .join(", ");
            if op.itype == IType::PushPop {
                format!("{} {{{}}}", ins.name, args_str)
            } else {
                format!("{} {}", ins.name, args_str)
            }
        }
    }

    // Lay out the program, then resolve fixups. Jumps, calls and pc-relative loads and
    // stores with a symbolic target start in their one word form when the target is
    // not yet known. After a layout pass, any that can't reach their target are marked
    // long and the layout is redone. Forms only ever lengthen, so this stops.
    pub fn assemble(&mut self, stmts: &[(Stmt, crate::parser::Span)]) -> Result<(), String> {
        loop {
            self.pass1(stmts)?;
            let mut grew = false;
            for &(out_idx, stmt_idx) in &self.relaxable {
                if let OutputData::Instruction {
                    addr,
                    fixup_type,
                    fixup_expr: Some(expr),
                    ..
                } = &self.output[out_idx]
                {
                    // an undefined symbol is reported by handle_fixups
                    if let Ok(target) = Self::eval_expr_with_symbols(&self.symbols, expr) {
                        if !short_fits(*fixup_type, target - (*addr as i32 + 1)) {
                            grew |= self.long_stmts.insert(stmt_idx);
                        }
                    }
                }
            }
            if !grew {
                break;
            }
            if self.verbose {
                println!("relaxing: {} statements take the long form", self.long_stmts.len());
            }
        }
        self.handle_fixups()
    }

    fn pass1(&mut self, stmts: &[(Stmt, crate::parser::Span)]) -> Result<(), String> {
        let opcode_table = crate::isa::get_opcode_table();
        self.cur_addr = 0;
        self.output.clear();
        self.symbols.clear();
        self.relaxable.clear();

        for (i, (stmt, _span)) in stmts.iter().enumerate() {
            self.cur_stmt = i;
            match stmt {
                Stmt::Label(name) => {
                    if self.verbose {
                        println!("add label {}, address {:#x}", name, self.cur_addr);
                    }
                    if let Some(sym) = self.symbols.get_mut(name) {
                        if sym.resolved {
                            return Err(format!("Symbol {} already defined", name));
                        }
                        sym.addr = self.cur_addr;
                        sym.resolved = true;
                    } else {
                        self.symbols.insert(
                            name.clone(),
                            Symbol {
                                name: name.clone(),
                                addr: self.cur_addr,
                                resolved: true,
                            },
                        );
                    }
                }
                Stmt::Directive(name, args) => {
                    self.add_directive(name, args.clone())?;
                }
                Stmt::Instruction(ins) => {
                    let format = opcode_table
                        .get(ins.name.as_str())
                        .ok_or_else(|| format!("Unknown instruction {}", ins.name))?;
                    self.add_instruction(ins, format)?;
                }
            }
        }
        Ok(())
    }

    fn add_directive(&mut self, name: &str, args: Vec<Arg>) -> Result<(), String> {
        if self.verbose {
            println!("add directive {}", name);
        }
        if name == "word" {
            // one data word per value, each with its own fixup
            if args.is_empty() {
                return Err("Expected argument for .word".into());
            }
            for arg in &args {
                let (val, string, fixup_type, fixup_sym) = match arg {
                    Arg::Expr(Expr::Sym(s)) => {
                        (0, format!(".word {}", s), FixupType::DataAbs16, Some(s.clone()))
                    }
                    Arg::Expr(e) => match self.eval_expr(e) {
                        Ok(v) => {
                            let v = (v & 0xffff) as u16;
                            (v, format!(".word {:04x}", v), FixupType::None, None)
                        }
                        Err(_) => return Err("Unresolved complex expression in .word".into()),
                    },
                    _ => return Err(".word expected expression".into()),
                };
                self.output.push(OutputData::Data {
                    addr: self.cur_addr,
                    length: 1,
                    string,
                    data: vec![val],
                    fixup_type,
                    fixup_sym,
                });
                self.cur_addr += 1;
            }
        } else if name == "ascii" || name == "asciiz" || name == "asciib" || name == "asciibz" {
            let arg = args
                .get(0)
                .ok_or(format!("Expected argument for .{}", name))?;
            let mut data = Vec::new();

            if let Arg::String(s) = arg {
                let mut bytes = s.clone();
                if name.ends_with("z") {
                    bytes.push(0);
                }
                // escaped, so a control character can't break the listing line
                let string = format!(".{} \"{}\"", name, s.escape_ascii());

                if name == "ascii" || name == "asciiz" {
                    for b in bytes {
                        data.push(b as u16);
                    }
                } else {
                    if bytes.len() % 2 != 0 {
                        bytes.push(0);
                    }
                    let mut i = 0;
                    while i < bytes.len() {
                        let pair = [bytes[i], bytes[i + 1]];
                        // byte 0 of a word is its low 8 bits (isa.txt)
                        data.push(u16::from_le_bytes(pair));
                        i += 2;
                    }
                }
                let len = data.len() as u16;
                self.output.push(OutputData::Data {
                    addr: self.cur_addr,
                    length: len,
                    string,
                    data,
                    fixup_type: FixupType::None,
                    fixup_sym: None,
                });
                self.cur_addr += len;
            } else {
                return Err(format!(".{} expected a string argument", name));
            }
        } else {
            return Err(format!("Directive {} not implemented", name));
        }
        Ok(())
    }

    // Alu format: OOOOO DDD AAA bbbbb. A symbolic b is patched in as a pc-relative
    // offset when a is pc and as an absolute value otherwise, so `add r1, pc, sym`
    // yields the address of sym either way.
    fn encode_alu(&self, opcode: u16, d: &Reg, a: &Reg, b: &Arg) -> Result<Encoding, String> {
        let opc = opcode >> 11;
        let is_shift = (0b01000..=0b01011).contains(&opc);
        let is_mem = opc >= 0b11000;

        if *d == Reg::Pc {
            return Err("pc cannot be a destination (only b<cond>, jal and pop write it)".into());
        }
        if is_mem && d.is_special() {
            return Err("load/store data register must be a general register".into());
        }
        if d.is_special() && opc != 0 {
            return Err(format!("{} can only be written by addnw (msr)", d.name()));
        }
        if d.is_special() && a.is_special() {
            return Err("only one of d and a may be a special register".into());
        }
        if let Arg::Reg(r) = b {
            if r.is_special() {
                return Err(format!("{} cannot be the b operand", r.name()));
            }
        }
        let special = d.is_special() || a.is_special();
        let mut op = opcode | (d.field() << 8) | (a.field() << 5);

        // b modes: 0XXXX imm4, 10BBB register (BBB != 0), 10000 imm16 in the next
        // word, 110is special access with b = 0 (i = 0) or imm16 (i = 1).
        let imm = match b {
            Arg::Reg(Reg::R(0)) => 0, // r0 reads as zero; encode as immediate 0
            Arg::Reg(r) => {
                if special {
                    return Err("register b operand cannot be combined with a special register".into());
                }
                return Ok(Encoding::word(op | 0b10000 | r.field()));
            }
            Arg::Expr(e) if Self::expr_has_symbol(e) => {
                op |= if special {
                    0b11010 | d.is_special() as u16
                } else {
                    0b10000
                };
                let fixup = if *a == Reg::Pc {
                    FixupType::PcRel16
                } else {
                    FixupType::Abs16
                };
                return Ok(Encoding::fixup(op, 2, fixup, e));
            }
            Arg::Expr(e) => self.eval_expr(e)?,
            Arg::String(_) => return Err("unexpected string operand".into()),
        };

        let imm4_ok = if is_shift {
            (0..=15).contains(&imm)
        } else {
            (-8..=7).contains(&imm)
        };
        if !special && imm4_ok {
            Ok(Encoding::word(op | (imm as u16 & 0xf)))
        } else if !(-32768..=65535).contains(&imm) {
            Err(format!("immediate {} does not fit in 16 bits", imm))
        } else if !special {
            Ok(Encoding::words(op | 0b10000, imm as u16))
        } else if imm == 0 {
            Ok(Encoding::word(op | 0b11000 | d.is_special() as u16))
        } else {
            Ok(Encoding::words(op | 0b11010 | d.is_special() as u16, imm as u16))
        }
    }

    // ldr/str with sp or pc as the base and a 7 bit unsigned word offset use the one
    // word special-base form (OOOOO DDD S ooooooo); everything else is alu format.
    fn encode_ldst(&self, opcode: u16, d: &Reg, a: &Reg, b: &Arg) -> Result<Encoding, String> {
        let opc = opcode >> 11;
        let has_special_base = opc == 0b11000 || opc == 0b11010;
        let base_is_pc = *a == Reg::Pc;

        if has_special_base && !d.is_special() && (*a == Reg::R(7) || base_is_pc) {
            if let Arg::Expr(e) = b {
                let op = opcode | (1 << 11) | (d.field() << 8) | ((base_is_pc as u16) << 7);
                if !Self::expr_has_symbol(e) {
                    let val = self.eval_expr(e)?;
                    if (0..=127).contains(&val) {
                        return Ok(Encoding::word(op | val as u16));
                    }
                } else if base_is_pc && !self.long_stmts.contains(&self.cur_stmt) {
                    // A known target takes the form that reaches it; a forward one
                    // starts short and is left to relaxation.
                    let in_range = match self.eval_expr(e) {
                        Ok(target) => (0..=127).contains(&(target - (self.cur_addr as i32 + 1))),
                        Err(_) => true,
                    };
                    if in_range {
                        return Ok(Encoding::fixup(op, 1, FixupType::PcRel7, e).relaxable());
                    }
                }
            }
        }
        self.encode_alu(opcode, d, a, b)
    }

    // Split an alu format instruction's arguments into d, a and b per its AType.
    fn alu_operands(&self, ins: &Instruction, op: &IFormat) -> Result<(Reg, Reg, Arg), String> {
        let arg_count = ins.args.len();
        let mut dest_arg = Arg::Reg(Reg::R(0));
        let mut a_arg = Arg::Reg(Reg::R(0));
        let mut b_arg = Arg::Expr(Expr::Num(0));
        let mut match_found = false;

        match op.atype {
            AType::None => {
                if arg_count == 0 {
                    match_found = true;
                }
            }
            AType::Dab => {
                if arg_count == 3 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    b_arg = ins.args[2].clone();
                    match_found = true;
                } else if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    b_arg = ins.args[1].clone();
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    b_arg = ins.args[0].clone();
                    match_found = true;
                }
            }
            AType::DabLs => {
                if arg_count == 3 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    b_arg = ins.args[2].clone();
                    match_found = true;
                } else if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    if let Arg::Reg(_) = &ins.args[1] {
                        a_arg = ins.args[1].clone();
                    } else {
                        b_arg = ins.args[1].clone();
                    }
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    match_found = true;
                }
            }
            AType::Db => {
                let temp_arg;
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    temp_arg = ins.args[1].clone();
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    temp_arg = ins.args[0].clone();
                    match_found = true;
                } else {
                    return Err(format!("Invalid arg count for {}", ins.name));
                }

                if let Arg::Reg(_) = &temp_arg {
                    if op.flags != IFormatFlag::ForceB {
                        a_arg = temp_arg;
                    } else {
                        b_arg = temp_arg;
                    }
                } else {
                    b_arg = temp_arg;
                }
            }
            AType::DaMinus1 => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    b_arg = Arg::Expr(Expr::Num(-1));
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    b_arg = Arg::Expr(Expr::Num(-1));
                    match_found = true;
                }
            }
            AType::Ab => {
                if arg_count == 2 {
                    a_arg = ins.args[0].clone();
                    b_arg = ins.args[1].clone();
                    match_found = true;
                } else if arg_count == 1 {
                    a_arg = ins.args[0].clone();
                    b_arg = ins.args[0].clone();
                    match_found = true;
                }
            }
            AType::DaPlus1 => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    b_arg = Arg::Expr(Expr::Num(1));
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    b_arg = Arg::Expr(Expr::Num(1));
                    match_found = true;
                }
            }
            AType::Dr0Zero => {
                if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    match_found = true;
                }
            }
            AType::Da0xff => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    b_arg = Arg::Expr(Expr::Num(0x00FF));
                    match_found = true;
                } else if arg_count == 1 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    b_arg = Arg::Expr(Expr::Num(0x00FF));
                    match_found = true;
                }
            }
            AType::Rol => {
                let temp_b;
                if arg_count == 3 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    temp_b = ins.args[2].clone();
                    match_found = true;
                } else if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[0].clone();
                    temp_b = ins.args[1].clone();
                    match_found = true;
                } else {
                    return Err(format!("Invalid arg count for {}", ins.name));
                }

                match temp_b {
                    Arg::Expr(e) => {
                        b_arg = Arg::Expr(Expr::Sub(Box::new(Expr::Num(16)), Box::new(e)));
                    }
                    _ => return Err("Shift amount for rol must be an expression".into()),
                }
            }
            AType::Mrs => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = ins.args[1].clone();
                    if !matches!(&a_arg, Arg::Reg(r) if r.is_special()) {
                        return Err("mrs source must be a special register (pc or cr)".into());
                    }
                    match_found = true;
                }
            }
            AType::Msr => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    if !matches!(&dest_arg, Arg::Reg(r) if r.is_special()) {
                        return Err("msr destination must be a special register (pc or cr)".into());
                    }
                    if let Arg::Reg(_) = &ins.args[1] {
                        a_arg = ins.args[1].clone();
                    } else {
                        b_arg = ins.args[1].clone();
                    }
                    match_found = true;
                }
            }
            AType::Adr => {
                if arg_count == 2 {
                    dest_arg = ins.args[0].clone();
                    a_arg = Arg::Reg(Reg::Pc);
                    b_arg = ins.args[1].clone();
                    if !matches!(&b_arg, Arg::Expr(_)) {
                        return Err("adr takes an address expression".into());
                    }
                    match_found = true;
                }
            }
            AType::Ret => {
                if arg_count == 0 {
                    a_arg = Arg::Reg(Reg::R(6));
                    match_found = true;
                }
            }
        }

        if !match_found {
            return Err(format!("Invalid arg count for {}", ins.name));
        }

        let d = match dest_arg {
            Arg::Reg(r) => r,
            _ => return Err("Dest arg must be register".into()),
        };
        let a = match a_arg {
            Arg::Reg(r) => r,
            _ => return Err("A arg must be register".into()),
        };
        Ok((d, a, b_arg))
    }

    // jmp/b and call: the one word pc-relative form when the target fits or is not yet
    // known (relaxation lengthens it if it then doesn't reach), otherwise jal through pc
    // with an imm16 offset. A register target is a jal through that register.
    fn encode_jump(&self, ins: &Instruction, op: &IFormat) -> Result<Encoding, String> {
        if ins.args.len() != 1 {
            return Err(format!("{} takes one operand", ins.name));
        }
        let (link, bits, fixup) = if op.itype == IType::Call {
            (Reg::R(6), 11, FixupType::Jal11)
        } else {
            (Reg::R(0), 10, FixupType::Branch10)
        };
        let target = &ins.args[0];
        let long = |b: &Arg| self.encode_alu(OP_JAL, &link, &Reg::Pc, b);

        match target {
            Arg::Reg(r) => self.encode_alu(OP_JAL, &link, r, &Arg::Expr(Expr::Num(0))),
            Arg::Expr(e) if Self::expr_has_symbol(e) => {
                let short = !self.long_stmts.contains(&self.cur_stmt)
                    && match self.eval_expr(e) {
                        Ok(t) => fits_signed(t - (self.cur_addr as i32 + 1), bits),
                        Err(_) => true,
                    };
                if short {
                    Ok(Encoding::fixup(op.opcode, 1, fixup, e).relaxable())
                } else {
                    long(target)
                }
            }
            Arg::Expr(e) => {
                let v = self.eval_expr(e)?;
                if fits_signed(v, bits) {
                    Ok(Encoding::word(op.opcode | (v as u16 & ((1 << bits) - 1))))
                } else {
                    long(target)
                }
            }
            Arg::String(_) => Err("unexpected string operand".into()),
        }
    }

    fn encode_jal(&self, ins: &Instruction, op: &IFormat) -> Result<Encoding, String> {
        let reg = |arg: &Arg| match arg {
            Arg::Reg(r) => Ok(r.clone()),
            _ => Err("jal d and a operands must be registers".to_string()),
        };
        match ins.args.as_slice() {
            [d, a, b] => self.encode_alu(op.opcode, &reg(d)?, &reg(a)?, b),
            [d, a] => self.encode_alu(op.opcode, &reg(d)?, &reg(a)?, &Arg::Expr(Expr::Num(0))),
            [Arg::Expr(e)] if Self::expr_has_symbol(e) => {
                Ok(Encoding::fixup(OP_JAL_SHORT, 1, FixupType::Jal11, e))
            }
            [Arg::Expr(e)] => {
                let v = self.eval_expr(e)?;
                if !fits_signed(v, 11) {
                    return Err(format!("jal offset {} does not fit in 11 bits", v));
                }
                Ok(Encoding::word(OP_JAL_SHORT | (v as u16 & 0x7ff)))
            }
            [Arg::Reg(_)] => Err("jal with one operand takes a pc-relative target; use `call reg` or `jal r6, reg`".into()),
            _ => Err("jal takes 1 to 3 operands".into()),
        }
    }

    // push/pop: OOOOO P0Crrrrrrrr, bit 10 = pc, bit 8 = cr, bits 7:0 = r7..r0.
    fn encode_push_pop(&self, ins: &Instruction, op: &IFormat) -> Result<Encoding, String> {
        if ins.args.is_empty() {
            return Err(format!("{} needs a register list", ins.name));
        }
        let mut mask = 0u16;
        for arg in &ins.args {
            let r = match arg {
                Arg::Reg(r) => r,
                _ => return Err(format!("{} register list may only contain registers", ins.name)),
            };
            let bit = match r {
                Reg::R(n) => 1 << n,
                Reg::Cr => 1 << 8,
                Reg::Pc => 1 << 10,
            };
            if mask & bit != 0 {
                return Err(format!("duplicate register {} in {} list", r.name(), ins.name));
            }
            mask |= bit;
        }
        Ok(Encoding::word(op.opcode | mask))
    }

    // crset/crclr: 10 1111 0 s mmmmmmmm, an 8 bit unsigned mask over cr[7:0].
    fn encode_cr_mask(&self, ins: &Instruction, op: &IFormat) -> Result<Encoding, String> {
        let mask = match ins.args.as_slice() {
            [Arg::Expr(e)] if !Self::expr_has_symbol(e) => self.eval_expr(e)?,
            _ => return Err(format!("{} takes a constant mask", ins.name)),
        };
        if !(0..=255).contains(&mask) {
            return Err(format!("{} mask {} does not fit in 8 bits", ins.name, mask));
        }
        Ok(Encoding::word(op.opcode | mask as u16))
    }

    fn encode_short_branch(&self, ins: &Instruction, op: &IFormat) -> Result<Encoding, String> {
        match ins.args.as_slice() {
            [Arg::Expr(e)] if Self::expr_has_symbol(e) => {
                Ok(Encoding::fixup(op.opcode, 1, FixupType::Branch10, e))
            }
            [Arg::Expr(e)] => {
                let v = self.eval_expr(e)?;
                if !fits_signed(v, 10) {
                    return Err(format!("short branch with too large offset {}", v));
                }
                Ok(Encoding::word(op.opcode | (v as u16 & 0x3ff)))
            }
            [Arg::Reg(_)] => Err("register on short branch".into()),
            _ => Err(format!("{} takes one offset operand", ins.name)),
        }
    }

    fn add_instruction(&mut self, ins: &Instruction, op: &IFormat) -> Result<(), String> {
        let enc = match op.itype {
            IType::Alu => {
                let (d, a, b) = self.alu_operands(ins, op)?;
                if (op.opcode >> 11) >= 0b11000 {
                    self.encode_ldst(op.opcode, &d, &a, &b)?
                } else {
                    self.encode_alu(op.opcode, &d, &a, &b)?
                }
            }
            IType::ShortBranch => self.encode_short_branch(ins, op)?,
            IType::Jump | IType::Call => self.encode_jump(ins, op)?,
            IType::Jal => self.encode_jal(ins, op)?,
            IType::PushPop => self.encode_push_pop(ins, op)?,
            IType::CrMask => self.encode_cr_mask(ins, op)?,
        };

        if enc.relaxable {
            self.relaxable.push((self.output.len(), self.cur_stmt));
        }
        self.output.push(OutputData::Instruction {
            addr: self.cur_addr,
            length: enc.length,
            string: self.ins_to_string(ins, op),
            op: enc.op,
            op2: enc.op2,
            fixup_type: enc.fixup_type,
            fixup_expr: enc.fixup_expr,
        });
        self.cur_addr += enc.length;

        Ok(())
    }

    fn handle_fixups(&mut self) -> Result<(), String> {
        for out in self.output.iter_mut() {
            match out {
                OutputData::Instruction {
                    addr,
                    op,
                    op2,
                    fixup_type,
                    fixup_expr,
                    ..
                } => {
                    if *fixup_type == FixupType::None {
                        continue;
                    }
                    let expr = fixup_expr
                        .as_ref()
                        .ok_or("fixup: instruction has no target expression")?;
                    let target = Self::eval_expr_with_symbols(&self.symbols, expr)?;
                    let next = *addr as i32 + 1;
                    match fixup_type {
                        FixupType::Abs16 => {
                            if !(-32768..=65535).contains(&target) {
                                return Err(format!("value {} does not fit in 16 bits", target));
                            }
                            *op2 = target as u16;
                        }
                        FixupType::PcRel16 => *op2 = (target - (next + 1)) as u16,
                        FixupType::PcRel7 => {
                            let offset = target - next;
                            if !(0..=127).contains(&offset) {
                                return Err(format!(
                                    "pc-relative load/store offset {} out of range 0..127",
                                    offset
                                ));
                            }
                            *op |= offset as u16;
                        }
                        FixupType::Branch10 => {
                            let offset = target - next;
                            if !fits_signed(offset, 10) {
                                return Err(format!("short branch with too large offset {}", offset));
                            }
                            *op |= offset as u16 & 0x3ff;
                        }
                        FixupType::Jal11 => {
                            let offset = target - next;
                            if !fits_signed(offset, 11) {
                                return Err(format!("jal offset {} does not fit in 11 bits", offset));
                            }
                            *op |= offset as u16 & 0x7ff;
                        }
                        FixupType::None | FixupType::DataAbs16 => {
                            return Err("Invalid fixup type for instruction".into());
                        }
                    }
                }
                OutputData::Data {
                    data,
                    fixup_type,
                    fixup_sym,
                    ..
                } => {
                    if *fixup_type != FixupType::DataAbs16 {
                        continue;
                    }
                    let name = fixup_sym.as_ref().ok_or("fixup: data has no symbol")?;
                    let sym = self
                        .symbols
                        .get(name)
                        .ok_or_else(|| format!("fixup: unknown symbol '{}'", name))?;
                    if !sym.resolved {
                        return Err(format!("fixup: referring to unresolved symbol '{}'", name));
                    }
                    if let Some(first) = data.first_mut() {
                        *first = sym.addr;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn output_hex(&self, path: &str) -> std::io::Result<()> {
        let mut file = File::create(path)?;
        for out in &self.output {
            match out {
                OutputData::Instruction {
                    addr,
                    length,
                    string,
                    op,
                    op2,
                    ..
                } => {
                    writeln!(file, "{:04x} // 0x{:04x} {}", op, addr, string)?;
                    if *length == 2 {
                        writeln!(file, "{:04x}", op2)?;
                    }
                }
                OutputData::Data {
                    addr,
                    length: _,
                    string,
                    data,
                    ..
                } => {
                    for (i, d) in data.iter().enumerate() {
                        if i == 0 {
                            writeln!(file, "{:04x} // 0x{:04x} {}", d, addr, string)?;
                        } else {
                            writeln!(file, "{:04x}", d)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn output_hex2(&self, path: &str) -> std::io::Result<()> {
        let mut file = File::create(path)?;
        for out in &self.output {
            match out {
                OutputData::Instruction {
                    addr,
                    length,
                    string,
                    op,
                    op2,
                    ..
                } => {
                    writeln!(file, "0x{:04x}, // 0x{:04x} {}", op, addr, string)?;
                    if *length == 2 {
                        writeln!(file, "0x{:04x},", op2)?;
                    }
                }
                OutputData::Data {
                    addr,
                    length: _,
                    string,
                    data,
                    ..
                } => {
                    for (i, d) in data.iter().enumerate() {
                        if i == 0 {
                            writeln!(file, "0x{:04x}, // 0x{:04x} {}", d, addr, string)?;
                        } else {
                            writeln!(file, "0x{:04x},", d)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn output_binary(&self, path: &str) -> std::io::Result<()> {
        let mut file = File::create(path)?;
        for out in &self.output {
            match out {
                OutputData::Instruction {
                    length, op, op2, ..
                } => {
                    file.write_all(&op.to_be_bytes())?;
                    if *length == 2 {
                        file.write_all(&op2.to_be_bytes())?;
                    }
                }
                OutputData::Data { data, .. } => {
                    for d in data {
                        file.write_all(&d.to_be_bytes())?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chumsky::Parser;

    fn assemble(src: &str) -> Codegen {
        let stmts = crate::parser::parser()
            .parse(src)
            .into_output()
            .expect("parse failed");
        let mut code = Codegen::new(false);
        code.assemble(&stmts).expect("assembly failed");
        code
    }

    fn pad(n: usize) -> String {
        ".word 0\n".repeat(n)
    }

    fn sym(code: &Codegen, name: &str) -> u16 {
        code.symbols[name].addr
    }

    // (length, op, op2) of the instruction at addr
    fn ins_at(code: &Codegen, at: u16) -> (u16, u16, u16) {
        for out in &code.output {
            if let OutputData::Instruction { addr, length, op, op2, .. } = out {
                if *addr == at {
                    return (*length, *op, *op2);
                }
            }
        }
        panic!("no instruction at {:#x}", at);
    }

    #[test]
    fn forward_call_in_reach_is_one_word() {
        let code = assemble(&format!("call f\n{}f:\nret\n", pad(1000)));
        assert_eq!(ins_at(&code, 0), (1, OP_JAL_SHORT | 1000, 0));
        assert_eq!(sym(&code, "f"), 1001);
    }

    #[test]
    fn forward_call_out_of_reach_is_long() {
        let code = assemble(&format!("call f\n{}f:\nret\n", pad(1024)));
        let (len, _, op2) = ins_at(&code, 0);
        assert_eq!(len, 2);
        assert_eq!(sym(&code, "f"), 1026);
        assert_eq!(op2, 1026 - 2);
    }

    #[test]
    fn forward_jmp_lengthens_past_branch_reach() {
        let code = assemble(&format!("jmp f\n{}f:\nret\n", pad(512)));
        assert_eq!(ins_at(&code, 0).0, 2);
        let code = assemble(&format!("jmp f\n{}f:\nret\n", pad(511)));
        assert_eq!(ins_at(&code, 0).0, 1);
    }

    #[test]
    fn forward_pc_load_lengthens_past_imm7() {
        let code = assemble(&format!("ldr r1, pc, lit\n{}lit:\n.word 0\n", pad(127)));
        assert_eq!(ins_at(&code, 0).0, 1);
        let code = assemble(&format!("ldr r1, pc, lit\n{}lit:\n.word 0\n", pad(128)));
        let (len, _, op2) = ins_at(&code, 0);
        assert_eq!(len, 2);
        assert_eq!(op2, sym(&code, "lit") - 2);
    }

    // The call lengthens on the first pass, which pushes the jmp over it one word out
    // of reach on the second.
    #[test]
    fn lengthening_cascades() {
        let code = assemble(&format!(
            "jmp near\ncall far\n{}near:\n{}far:\nret\n",
            pad(510),
            pad(1100)
        ));
        assert_eq!(ins_at(&code, 0).0, 2);
        assert_eq!(ins_at(&code, 2).0, 2);
        assert_eq!(sym(&code, "near"), 514);
        assert_eq!(ins_at(&code, 0).2, 514 - 2);
    }

    #[test]
    fn backward_targets_take_the_form_that_reaches() {
        let code = assemble(&format!("top:\n{}jmp top\ncall top\n", pad(511)));
        assert_eq!(ins_at(&code, 511).0, 1);
        assert_eq!(ins_at(&code, 512).0, 1);
        let code = assemble(&format!("top:\n{}jmp top\n", pad(512)));
        assert_eq!(ins_at(&code, 512).0, 2);
    }

    #[test]
    fn conditional_branch_out_of_reach_is_an_error() {
        let src = format!("beq f\n{}f:\n", pad(512));
        let stmts = crate::parser::parser()
            .parse(&src)
            .into_output()
            .unwrap();
        let mut code = Codegen::new(false);
        assert!(code.assemble(&stmts).is_err());
    }
}
