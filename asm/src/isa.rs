#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IType {
    Alu,
    ShortBranch,
    ShortOrLongBranch,
    LongBranch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AType {
    None,     // nop
    Dab,      // add D, A, B
    DabLs,    // ldr r0, r1, r2
    Db,       // add D, B    --- add D, r0, B
    D,        // b   D
    DaMinus1, // not D, A    --- xor D, A, #-1
    Ab,       // tst A, B    --- xor r0, A, B
    DaPlus1,  // inc D, A    --- add D, A, #1
    Dr0Zero,  // clr D       --- addnw D, r0, #0
    Da0xff,   // uxtb D, A   --- and D, A, #0x00FF
    Rol,      // rol D, A, n --- ror D, A, 16-n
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reg {
    R(u8), // r0-r7
    Pc,    // r8
    Lr,    // r9
    Sp,    // r10
    Cr,    // r11
}

impl Reg {
    pub fn to_num(&self) -> u8 {
        match self {
            Reg::R(n) => *n,
            Reg::Pc => 8,
            Reg::Lr => 9,
            Reg::Sp => 10,
            Reg::Cr => 11,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    Reg(Reg),
    Expr(Expr),
    String(String),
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

    add!("addnw", 0b00000 << 11, IType::Alu, AType::Dab);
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

    add!("ldr", 0b01100 << 11, IType::Alu, AType::DabLs);
    add!("str", 0b01101 << 11, IType::Alu, AType::DabLs);

    add!(
        "beq",
        (0b10000 << 11) | (0b0000 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bne",
        (0b10000 << 11) | (0b0001 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bcs",
        (0b10000 << 11) | (0b0010 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bhs",
        (0b10000 << 11) | (0b0010 << 10),
        IType::ShortBranch,
        AType::D
    ); // same as bcs
    add!(
        "bcc",
        (0b10000 << 11) | (0b0011 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "blo",
        (0b10000 << 11) | (0b0011 << 10),
        IType::ShortBranch,
        AType::D
    ); // same as bcc
    add!(
        "bmi",
        (0b10000 << 11) | (0b0100 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bpl",
        (0b10000 << 11) | (0b0101 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bvs",
        (0b10000 << 11) | (0b0110 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bvc",
        (0b10000 << 11) | (0b0111 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bhi",
        (0b10000 << 11) | (0b1000 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bls",
        (0b10000 << 11) | (0b1001 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bge",
        (0b10000 << 11) | (0b1010 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "blt",
        (0b10000 << 11) | (0b1011 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "bgt",
        (0b10000 << 11) | (0b1100 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "ble",
        (0b10000 << 11) | (0b1101 << 10),
        IType::ShortBranch,
        AType::D
    );
    add!(
        "b",
        (0b10000 << 11) | (0b1110 << 10),
        IType::ShortOrLongBranch,
        AType::D
    );
    add!(
        "bl",
        (0b10000 << 11) | (0b1110 << 10) | (1 << 9),
        IType::LongBranch,
        AType::D
    );

    // pseudo instructions

    // Data Movement / Copies
    add!("nop", 0b00000 << 11, IType::Alu, AType::None); // addnw r0, r0, #0
    add!("mov", 0b00000 << 11, IType::Alu, AType::Db); // addnw d, a, #0 or addnw d, r0, b
    add!("movs", 0b00001 << 11, IType::Alu, AType::Db);       // add d, a, #0 or add d, r0, b
    add!("clr", 0b00000 << 11, IType::Alu, AType::Dr0Zero);   // addnw d, r0, #0

    // Arithmetic & Negation
    add!(
        "neg",
        0b00011 << 11,
        IType::Alu,
        AType::Db,
        IFormatFlag::ForceB
    ); // sub d, r0, b or sub d, r0, d
    add!("inc", 0b00001 << 11, IType::Alu, AType::DaPlus1);   // add d, a, #1
    add!("dec", 0b00011 << 11, IType::Alu, AType::DaPlus1);   // sub d, a, #1
    add!("incnw", 0b00000 << 11, IType::Alu, AType::DaPlus1); // addnw d, a, #1
    add!("decnw", 0b00000 << 11, IType::Alu, AType::DaMinus1); // addnw d, a, #-1

    // Logical, Shifts & Rotates
    add!("not", 0b00111 << 11, IType::Alu, AType::DaMinus1); // xor d, a, #-1
    add!("uxtb", 0b00101 << 11, IType::Alu, AType::Da0xff);   // and d, a, #0x00ff
    add!("rol", 0b01011 << 11, IType::Alu, AType::Rol);       // ror d, a, 16-n

    // Comparisons & Tests
    add!("cmp", 0b00011 << 11, IType::Alu, AType::Ab); // sub r0, a, b
    add!("cmn", 0b00001 << 11, IType::Alu, AType::Ab); // add r0, a, b
    add!("tst", 0b00101 << 11, IType::Alu, AType::Ab); // and r0, a, b
    add!("teq", 0b00111 << 11, IType::Alu, AType::Ab); // xor r0, a, b

    // Control Flow & Branches
    add!(
        "jmp",
        (0b10000 << 11) | (0b1110 << 10),
        IType::ShortOrLongBranch,
        AType::D
    );
    add!(
        "call",
        (0b10000 << 11) | (0b1110 << 10) | (1 << 9),
        IType::LongBranch,
        AType::D
    );
    add!("ret", 0xBC09, IType::Alu, AType::None);             // b lr

    table
}
