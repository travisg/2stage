#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IType {
    Alu,         // OOOOO DDD AAA bbbbb, including the general load/store forms
    ShortBranch, // b<cond> target: 10 CCCC oooooooooo
    Jump,        // jmp: b target when it is known to fit, else jal r0, pc, #offset
    Call,        // call: jal #simm11 when it is known to fit, else jal r6, pc, #offset
    Jal,         // jal d, a, b | jal d, a | jal target
    PushPop,     // push/pop reglist: OOOOO P0Crrrrrrrr
    CrMask,      // crset/crclr #mask: 10 1111 0 s mmmmmmmm
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AType {
    None,     // nop
    Dab,      // add D, A, B
    DabLs,    // ldr r0, r1, r2
    Db,       // add D, B    --- add D, r0, B
    DaMinus1, // not D, A    --- xor D, A, #-1
    Ab,       // tst A, B    --- xor r0, A, B
    DaPlus1,  // inc D, A    --- add D, A, #1
    Dr0Zero,  // clr D       --- addnw D, r0, #0
    Da0xff,   // uxtb D, A   --- and D, A, #0x00FF
    Rol,      // rol D, A, n --- ror D, A, 16-n
    Mrs,      // mrs D, S    --- addnw D, S, #0 (S special)
    Msr,      // msr S, A    --- addnw S, A, #0 / addnw S, r0, #imm (S special)
    Adr,      // adr D, sym  --- addnw D, pc, #(sym - next pc)
    Ret,      // ret         --- jal r0, r6, #0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IFormatFlag {
    None,
    ForceB, // force argument into the B slot, even if it's a register
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IFormat {
    pub opcode: u16,
    pub itype: IType,
    pub atype: AType,
    pub flags: IFormatFlag,
}

impl IFormat {
    pub const fn new(opcode: u16, itype: IType, atype: AType, flags: IFormatFlag) -> Self {
        Self {
            opcode,
            itype,
            atype,
            flags,
        }
    }
}

// Represent an expression in the assembly language, e.g. for constants and offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Num(i32),
    Sym(String),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Shl(Box<Expr>, Box<Expr>),
    Shr(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Xor(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
}

// r0-r7 are the general registers (sp is r7, lr is r6). pc and cr are the special
// registers, reachable only through the 110is b-mode escape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reg {
    R(u8), // r0-r7
    Pc,    // special reg 0
    Cr,    // special reg 3
}

impl Reg {
    pub fn is_special(&self) -> bool {
        !matches!(self, Reg::R(_))
    }

    // Value of the 3 bit D/A field: the register number, or the special register number.
    pub fn field(&self) -> u16 {
        match self {
            Reg::R(n) => *n as u16,
            Reg::Pc => 0,
            Reg::Cr => 3,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Reg::R(n) => format!("r{}", n),
            Reg::Pc => "pc".to_string(),
            Reg::Cr => "cr".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Reg(Reg),
    Expr(Expr),
    String(Vec<u8>), // bytes: source text as UTF-8, an escape as its one byte
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub name: String,
    pub args: Vec<Arg>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Label(String),
    Instruction(Instruction),
    Directive(String, Vec<Arg>),
}

pub const OP_ADDNW: u16 = 0b00000 << 11;
pub const OP_JAL: u16 = 0b01100 << 11;
pub const OP_JAL_SHORT: u16 = 0b01101 << 11;
pub const OP_B: u16 = (0b10000 << 11) | (0b1110 << 10);

pub fn get_opcode_table() -> std::collections::HashMap<&'static str, IFormat> {
    let mut table = std::collections::HashMap::new();

    // Helper macro to make table population cleaner
    macro_rules! add {
        ($name:expr, $opcode:expr, $itype:expr, $atype:expr) => {
            table.insert(
                $name,
                IFormat::new($opcode, $itype, $atype, IFormatFlag::None),
            );
        };
        ($name:expr, $opcode:expr, $itype:expr, $atype:expr, $flags:expr) => {
            table.insert($name, IFormat::new($opcode, $itype, $atype, $flags));
        };
    }

    add!("addnw", OP_ADDNW, IType::Alu, AType::Dab);
    add!("add", 0b00001 << 11, IType::Alu, AType::Dab);
    add!("adc", 0b00010 << 11, IType::Alu, AType::Dab);
    add!("sub", 0b00011 << 11, IType::Alu, AType::Dab);
    add!("sbc", 0b00100 << 11, IType::Alu, AType::Dab);
    add!("and", 0b00101 << 11, IType::Alu, AType::Dab);
    add!("or", 0b00110 << 11, IType::Alu, AType::Dab);
    add!("xor", 0b00111 << 11, IType::Alu, AType::Dab);
    add!("lsl", 0b01000 << 11, IType::Alu, AType::Dab);
    add!("lsr", 0b01001 << 11, IType::Alu, AType::Dab);
    add!("asr", 0b01010 << 11, IType::Alu, AType::Dab);
    add!("ror", 0b01011 << 11, IType::Alu, AType::Dab);

    add!("jal", OP_JAL, IType::Jal, AType::None);

    add!("pop", 0b01110 << 11, IType::PushPop, AType::None);
    add!("push", 0b01111 << 11, IType::PushPop, AType::None);

    add!("ldr", 0b11000 << 11, IType::Alu, AType::DabLs);
    add!("str", 0b11010 << 11, IType::Alu, AType::DabLs);
    add!("ldrb", 0b11100 << 11, IType::Alu, AType::DabLs);
    add!("strb", 0b11101 << 11, IType::Alu, AType::DabLs);

    add!(
        "beq",
        (0b10000 << 11) | (0b0000 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bne",
        (0b10000 << 11) | (0b0001 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bcs",
        (0b10000 << 11) | (0b0010 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bhs",
        (0b10000 << 11) | (0b0010 << 10),
        IType::ShortBranch,
        AType::None
    ); // same as bcs
    add!(
        "bcc",
        (0b10000 << 11) | (0b0011 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "blo",
        (0b10000 << 11) | (0b0011 << 10),
        IType::ShortBranch,
        AType::None
    ); // same as bcc
    add!(
        "bmi",
        (0b10000 << 11) | (0b0100 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bpl",
        (0b10000 << 11) | (0b0101 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bvs",
        (0b10000 << 11) | (0b0110 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bvc",
        (0b10000 << 11) | (0b0111 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bhi",
        (0b10000 << 11) | (0b1000 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bls",
        (0b10000 << 11) | (0b1001 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bge",
        (0b10000 << 11) | (0b1010 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "blt",
        (0b10000 << 11) | (0b1011 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "bgt",
        (0b10000 << 11) | (0b1100 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!(
        "ble",
        (0b10000 << 11) | (0b1101 << 10),
        IType::ShortBranch,
        AType::None
    );
    add!("b", OP_B, IType::ShortBranch, AType::None); // unconditional short branch (cond al)

    add!("crclr", (0b101111 << 10) | (0 << 8), IType::CrMask, AType::None);
    add!("crset", (0b101111 << 10) | (1 << 8), IType::CrMask, AType::None);

    // pseudo instructions

    // Data Movement / Copies
    add!("nop", OP_ADDNW, IType::Alu, AType::None); // addnw r0, r0, #0
    add!("mov", OP_ADDNW, IType::Alu, AType::Db); // addnw d, a, #0 or addnw d, r0, b
    add!("movs", 0b00001 << 11, IType::Alu, AType::Db); // add d, a, #0 or add d, r0, b
    add!("clr", OP_ADDNW, IType::Alu, AType::Dr0Zero); // addnw d, r0, #0
    add!("mrs", OP_ADDNW, IType::Alu, AType::Mrs); // addnw d, s, #0
    add!("msr", OP_ADDNW, IType::Alu, AType::Msr); // addnw s, a, #0 or addnw s, r0, #imm
    add!("adr", OP_ADDNW, IType::Alu, AType::Adr); // addnw d, pc, #offset

    // Arithmetic & Negation
    add!(
        "neg",
        0b00011 << 11,
        IType::Alu,
        AType::Db,
        IFormatFlag::ForceB
    ); // sub d, r0, b or sub d, r0, d
    add!("inc", 0b00001 << 11, IType::Alu, AType::DaPlus1); // add d, a, #1
    add!("dec", 0b00011 << 11, IType::Alu, AType::DaPlus1); // sub d, a, #1
    add!("incnw", OP_ADDNW, IType::Alu, AType::DaPlus1); // addnw d, a, #1
    add!("decnw", OP_ADDNW, IType::Alu, AType::DaMinus1); // addnw d, a, #-1

    // Logical, Shifts & Rotates
    add!("not", 0b00111 << 11, IType::Alu, AType::DaMinus1); // xor d, a, #-1
    add!("uxtb", 0b00101 << 11, IType::Alu, AType::Da0xff); // and d, a, #0x00ff
    add!("rol", 0b01011 << 11, IType::Alu, AType::Rol); // ror d, a, 16-n

    // Comparisons & Tests
    add!("cmp", 0b00011 << 11, IType::Alu, AType::Ab); // sub r0, a, b
    add!("cmn", 0b00001 << 11, IType::Alu, AType::Ab); // add r0, a, b
    add!("tst", 0b00101 << 11, IType::Alu, AType::Ab); // and r0, a, b
    add!("teq", 0b00111 << 11, IType::Alu, AType::Ab); // xor r0, a, b

    // Control Flow & Branches
    add!("jmp", OP_B, IType::Jump, AType::None); // b target or jal r0, pc, #offset / jal r0, reg, #0
    add!("call", OP_JAL_SHORT, IType::Call, AType::None); // jal #offset or jal r6, pc, #offset / jal r6, reg, #0
    add!("ret", OP_JAL, IType::Alu, AType::Ret); // jal r0, r6, #0

    table
}
