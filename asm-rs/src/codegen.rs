use crate::isa::{AType, Arg, Expr, IFormat, IFormatFlag, IType, Instruction, Reg, Stmt};
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixupType {
    None,
    ShortBranch,
    LongBranch,
    SymbolLong,
    DataSymbolLong,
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
        fixup_sym: Option<String>,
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

pub struct Codegen {
    pub cur_addr: u16,
    pub output: Vec<OutputData>,
    pub symbols: HashMap<String, Symbol>,
    pub verbose: bool,
}

impl Codegen {
    pub fn new(verbose: bool) -> Self {
        Self {
            cur_addr: 0,
            output: Vec::new(),
            symbols: HashMap::new(),
            verbose,
        }
    }

    pub fn eval_expr(&self, expr: &Expr) -> Result<i32, String> {
        match expr {
            Expr::Num(n) => Ok(*n),
            Expr::Sym(sym) => {
                if let Some(s) = self.symbols.get(sym) {
                    if s.resolved {
                        Ok(s.addr as i32)
                    } else {
                        Err(format!("Symbol '{}' not resolved yet", sym))
                    }
                } else {
                    Err(format!("Symbol '{}' not found", sym))
                }
            }
            Expr::Add(l, r) => Ok(self.eval_expr(l)? + self.eval_expr(r)?),
            Expr::Sub(l, r) => Ok(self.eval_expr(l)? - self.eval_expr(r)?),
            Expr::Mul(l, r) => Ok(self.eval_expr(l)? * self.eval_expr(r)?),
            Expr::Div(l, r) => {
                let denom = self.eval_expr(r)?;
                if denom == 0 {
                    Err("Divide by zero".to_string())
                } else {
                    Ok(self.eval_expr(l)? / denom)
                }
            }
            Expr::Shl(l, r) => Ok(self.eval_expr(l)? << self.eval_expr(r)?),
            Expr::Shr(l, r) => Ok(self.eval_expr(l)? >> self.eval_expr(r)?),
            Expr::And(l, r) => Ok(self.eval_expr(l)? & self.eval_expr(r)?),
            Expr::Or(l, r) => Ok(self.eval_expr(l)? | self.eval_expr(r)?),
            Expr::Xor(l, r) => Ok(self.eval_expr(l)? ^ self.eval_expr(r)?),
            Expr::Neg(v) => Ok(-self.eval_expr(v)?),
            Expr::Not(v) => Ok(!self.eval_expr(v)?),
        }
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
            Arg::Reg(r) => match r {
                Reg::R(n) => format!("r{}", n),
                Reg::Lr => "lr".to_string(),
                Reg::Sp => "sp".to_string(),
                Reg::Pc => "pc".to_string(),
                Reg::Cr => "cr".to_string(),
            },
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
            Arg::String(s) => format!("\"{}\"", s),
        }
    }

    fn ins_to_string(&self, ins: &Instruction) -> String {
        if ins.args.is_empty() {
            ins.name.clone()
        } else {
            let args_str = ins
                .args
                .iter()
                .map(|a| self.arg_to_string(a))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{} {}", ins.name, args_str)
        }
    }

    pub fn pass1(&mut self, stmts: Vec<(Stmt, crate::parser::Span)>) -> Result<(), String> {
        let opcode_table = crate::isa::get_opcode_table();

        for (stmt, _span) in stmts {
            match stmt {
                Stmt::Label(name) => {
                    if self.verbose {
                        println!("add label {}, address {:#x}", name, self.cur_addr);
                    }
                    if let Some(sym) = self.symbols.get_mut(&name) {
                        if sym.resolved {
                            return Err(format!("Symbol {} already defined", name));
                        }
                        sym.addr = self.cur_addr;
                        sym.resolved = true;
                    } else {
                        self.symbols.insert(
                            name.clone(),
                            Symbol {
                                name,
                                addr: self.cur_addr,
                                resolved: true,
                            },
                        );
                    }
                }
                Stmt::Directive(name, args) => {
                    self.add_directive(&name, args)?;
                }
                Stmt::Instruction(ins) => {
                    let format = opcode_table
                        .get(ins.name.as_str())
                        .ok_or_else(|| format!("Unknown instruction {}", ins.name))?;
                    self.add_instruction(&ins, format)?;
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
            let arg = args.get(0).ok_or("Expected argument for .word")?;
            let mut data = Vec::new();
            let mut fixup_type = FixupType::None;
            let mut fixup_sym = None;
            let mut string = format!(".word");

            match arg {
                Arg::Expr(e) => {
                    if let Expr::Sym(s) = e {
                        fixup_type = FixupType::DataSymbolLong;
                        fixup_sym = Some(s.clone());
                        string = format!(".word {}", s);
                        data.push(0);
                    } else if let Ok(val) = self.eval_expr(e) {
                        data.push((val & 0xffff) as u16);
                        string = format!(".word {:04x}", val & 0xffff);
                    } else {
                        return Err("Unresolved complex expression in .word".into());
                    }
                }
                _ => return Err(".word expected expression".into()),
            }

            let len = data.len() as u16;
            self.output.push(OutputData::Data {
                addr: self.cur_addr,
                length: len,
                string,
                data,
                fixup_type,
                fixup_sym,
            });
            self.cur_addr += len;
        } else if name == "ascii" || name == "asciiz" || name == "asciib" || name == "asciibz" {
            let arg = args
                .get(0)
                .ok_or(format!("Expected argument for .{}", name))?;
            let mut data = Vec::new();

            if let Arg::String(s) = arg {
                let mut bytes = s.clone().into_bytes();
                if name.ends_with("z") {
                    bytes.push(0);
                }
                let string = format!(".{} '{}'", name, s);

                if name.starts_with("ascii") {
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
                        let word = if cfg!(target_endian = "little") {
                            u16::from_le_bytes(pair)
                        } else {
                            u16::from_be_bytes(pair)
                        };
                        data.push(word);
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

    fn add_instruction(&mut self, ins: &Instruction, op: &IFormat) -> Result<(), String> {
        let mut i_op = op.opcode;
        let mut i_op2 = 0;
        let mut i_length = 1;
        let mut fixup_type = FixupType::None;
        let mut fixup_sym = None;
        let mut fixup_expr: Option<Expr> = None;

        let arg_count = ins.args.len();
        let mut dest_arg = Arg::Reg(Reg::R(0));
        let mut a_arg = Arg::Reg(Reg::R(0));
        let mut b_arg = Arg::Expr(Expr::Num(0));
        let mut match_found = false;

        if op.itype == IType::Alu {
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
                        return Err(format!("Invalid arg count for ATYPE_DB"));
                    }

                    if match_found {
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
                }
                AType::D => {
                    if arg_count == 1 {
                        dest_arg = ins.args[0].clone();
                        match_found = true;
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
                        a_arg = Arg::Reg(Reg::R(0));
                        b_arg = Arg::Expr(Expr::Num(0));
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
                        return Err(format!("Invalid arg count for AType::Rol"));
                    }

                    if match_found {
                        match temp_b {
                            Arg::Expr(e) => {
                                b_arg = Arg::Expr(Expr::Sub(
                                    Box::new(Expr::Num(16)),
                                    Box::new(e),
                                ));
                            }
                            _ => return Err(format!("Shift amount for rol must be an expression")),
                        }
                    }
                }
            }

            if !match_found {
                return Err(format!(
                    "Failed to match AType for instruction {}",
                    ins.name
                ));
            }

            let mut d_special = false;
            let mut a_special = false;

            // Handle dest_arg
            if let Arg::Reg(r) = &dest_arg {
                let r_num = r.to_num();
                i_op |= ((r_num & 0x7) as u16) << 8;
                if r_num >= 8 {
                    d_special = true;
                }
            } else {
                return Err(format!("Dest arg must be register"));
            }

            // Handle a_arg
            if let Arg::Reg(r) = &a_arg {
                let r_num = r.to_num();
                i_op |= ((r_num & 0x7) as u16) << 5;
                if r_num >= 8 {
                    a_special = true;
                }
            } else {
                return Err(format!("A arg must be register"));
            }

            // Handle b_arg
            match &b_arg {
                Arg::Reg(r) => {
                    if d_special || a_special {
                        return Err(format!("b cannot be register with special d or a"));
                    }
                    i_op |= (0b10 << 3) | (r.to_num() as u16);
                }
                Arg::Expr(e) => {
                    if let Expr::Sym(s) = e {
                        // It's a label ID
                        fixup_type = FixupType::SymbolLong;
                        fixup_sym = Some(s.clone());

                        i_op |= 0b11 << 3;
                        if a_special {
                            i_op |= 1 << 0;
                        }
                        if d_special {
                            i_op |= 1 << 1;
                        }

                        i_op |= 1 << 2;
                        i_op2 = 0; // patched later
                        i_length = 2;
                    } else if let Ok(val) = self.eval_expr(e) {
                        if !d_special && !a_special && val < 8 && val >= -7 {
                            // 4 bit immediate
                            i_op |= (0 << 4) | ((val & 0xf) as u16);
                        } else {
                            // special regs or large immediate => 16 bit
                            i_op |= 0b11 << 3;
                            if a_special {
                                i_op |= 1 << 0;
                            }
                            if d_special {
                                i_op |= 1 << 1;
                            }

                            if val != 0 {
                                i_op |= 1 << 2;
                                i_op2 = (val & 0xffff) as u16;
                                i_length = 2;
                            }
                        }
                    } else {
                        return Err(format!(
                            "Unable to evaluate complex expression for b_arg in pass 1"
                        ));
                    }
                }
                Arg::String(_) => return Err("Unexpected string argument".to_string()),
            }
        } else if op.itype == IType::ShortBranch
            || op.itype == IType::LongBranch
            || op.itype == IType::ShortOrLongBranch
        {
            if arg_count != 1 {
                return Err(format!("Invalid number of args for branch"));
            }
            let arg = &ins.args[0];

            let mut long_branch = op.itype == IType::LongBranch;
            if op.itype == IType::ShortOrLongBranch {
                match arg {
                    Arg::Reg(_) => long_branch = true,
                    Arg::Expr(e) if Self::expr_has_symbol(e) => long_branch = true,
                    Arg::Expr(e) => {
                        if let Ok(v) = self.eval_expr(e) {
                            if v >= 512 || v < -512 {
                                long_branch = true;
                            }
                        }
                    }
                    Arg::String(_) => return Err("Unexpected string argument".to_string()),
                }
            }

            if !long_branch {
                match arg {
                    Arg::Reg(_) => return Err("register on short branch".into()),
                    Arg::Expr(e) if Self::expr_has_symbol(e) => {
                        fixup_type = FixupType::ShortBranch;
                        fixup_expr = Some(e.clone());
                    }
                    Arg::Expr(e) => {
                        if let Ok(v) = self.eval_expr(e) {
                            if v >= 512 || v < -512 {
                                return Err(format!("short branch with too large offset {}", v));
                            }
                            i_op |= (v as u16) & 0x3ff;
                        }
                    }
                    Arg::String(_) => return Err("Unexpected string argument".to_string()),
                }
            } else {
                i_op |= 0xf << 10; // NV condition
                match arg {
                    Arg::Reg(r) => {
                        if r.to_num() == 0 {
                            return Err("cannot generate register branch with r0".into());
                        }
                        i_op |= r.to_num() as u16;
                    }
                    Arg::Expr(e) if Self::expr_has_symbol(e) => {
                        i_op2 = 0;
                        i_length += 1;
                        fixup_type = FixupType::LongBranch;
                        fixup_expr = Some(e.clone());
                    }
                    Arg::Expr(e) => {
                        if let Ok(v) = self.eval_expr(e) {
                            i_op2 = (v as u16) & 0xffff;
                            i_length += 1;
                        }
                    }
                    Arg::String(_) => return Err("Unexpected string argument".to_string()),
                }
            }
        } else {
            return Err("unhandled ITYPE".into());
        }

        self.output.push(OutputData::Instruction {
            addr: self.cur_addr,
            length: i_length,
            string: self.ins_to_string(ins),
            op: i_op,
            op2: i_op2,
            fixup_type,
            fixup_sym,
            fixup_expr,
        });
        self.cur_addr += i_length;

        Ok(())
    }

    pub fn handle_fixups(&mut self) -> Result<(), String> {
        let symbols = self.symbols.clone();
        for out in self.output.iter_mut() {
            let (fixup_type, fixup_sym_name, fixup_expr) = match out {
                OutputData::Instruction {
                    fixup_type,
                    fixup_sym,
                    fixup_expr,
                    ..
                } => (*fixup_type, fixup_sym.clone(), fixup_expr.clone()),
                OutputData::Data {
                    fixup_type,
                    fixup_sym,
                    ..
                } => (*fixup_type, fixup_sym.clone(), None),
            };

            if fixup_type == FixupType::None {
                continue;
            }
            let sym_addr = if let Some(sym_name) = fixup_sym_name {
                // Retrieve symbol
                if let Some(s) = self.symbols.get(&sym_name) {
                    if !s.resolved {
                        return Err(format!(
                            "fixup: referring to unresolved symbol '{}'",
                            sym_name
                        ));
                    }
                    s.addr
                } else {
                    return Err(format!("fixup: unknown symbol '{}'", sym_name));
                }
            } else {
                0
            };

            match out {
                OutputData::Instruction { op, op2, addr, .. } => match fixup_type {
                    FixupType::ShortBranch => {
                        let target = if let Some(expr) = fixup_expr.as_ref() {
                            Self::eval_expr_with_symbols(&symbols, expr)?
                        } else {
                            sym_addr as i32
                        };
                        let offset = target - (*addr as i32 + 1);
                        if offset >= 512 || offset < -512 {
                            return Err(format!("short branch with too large offset {}", offset));
                        }
                        *op |= (offset as u16) & 0x3ff;
                    }
                    FixupType::LongBranch => {
                        let target = if let Some(expr) = fixup_expr.as_ref() {
                            Self::eval_expr_with_symbols(&symbols, expr)?
                        } else {
                            sym_addr as i32
                        };
                        let offset = target - (*addr as i32 + 2);
                        *op2 = (offset as u16) & 0xffff;
                    }
                    FixupType::SymbolLong => {
                        *op2 = sym_addr & 0xffff;
                    }
                    _ => return Err("Invalid fixup type for instruction".into()),
                },
                OutputData::Data { data, .. } => {
                    if fixup_type == FixupType::DataSymbolLong {
                        if !data.is_empty() {
                            data[0] = sym_addr & 0xffff;
                        }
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
