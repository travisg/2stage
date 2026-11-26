use crate::isa::{Arg, Expr, Instruction, Reg, Stmt};
use chumsky::prelude::*;
use chumsky::text::ident;

pub type Span = chumsky::span::SimpleSpan;

pub fn parser<'a>() -> impl Parser<'a, &'a str, Vec<(Stmt, Span)>, extra::Err<Rich<'a, char>>> {
    let comment = just("//")
        .or(just(";"))
        .then(any().and_is(just('\n').not()).repeated())
        .padded();

    // A register name must end at an identifier boundary so that e.g. `sp_top` or
    // `r1_count` parse as symbols rather than a register followed by junk.
    let ident_char = any().filter(|c: &char| c.is_ascii_alphanumeric() || *c == '_');
    let reg = choice((
        just("r0").to(Reg::R(0)),
        just("r1").to(Reg::R(1)),
        just("r2").to(Reg::R(2)),
        just("r3").to(Reg::R(3)),
        just("r4").to(Reg::R(4)),
        just("r5").to(Reg::R(5)),
        just("r6").to(Reg::R(6)),
        just("r7").to(Reg::R(7)),
        just("sp").to(Reg::R(7)),
        just("lr").to(Reg::R(6)),
        just("pc").to(Reg::Pc),
        just("cr").to(Reg::Cr),
    ))
    .then_ignore(ident_char.not());

    // Number parsing: dec or hex
    let num = choice((
        just("0x").or(just("0X")).ignore_then(
            text::digits(16)
                .to_slice()
                .map(|s: &str| i32::from_str_radix(s, 16).unwrap()),
        ),
        just("-")
            .or_not()
            .then(text::digits(10).to_slice())
            .map(|(neg, s): (Option<_>, &str)| {
                let v = s.parse::<i32>().unwrap();
                if neg.is_some() { -v } else { v }
            }),
    ))
    .map(Expr::Num);

    // Expressions (Pratt parser could be used, or simple recursive desc)
    let space = just(' ').or(just('\t')).repeated();

    let mut expr = Recursive::declare();

    let atom = choice((
        num,
        ident().map(|s: &str| Expr::Sym(s.to_string())),
        expr.clone().delimited_by(
            just('(').padded_by(space.clone()),
            just(')').padded_by(space.clone()),
        ),
    ))
    .padded_by(space.clone());

    let unary = just('-')
        .padded_by(space.clone())
        .ignore_then(atom.clone())
        .map(|a| Expr::Neg(Box::new(a)))
        .or(just('~')
            .padded_by(space.clone())
            .ignore_then(atom.clone())
            .map(|a| Expr::Not(Box::new(a))))
        .or(atom);

    let mul = unary.clone().foldl(
        choice((
            just('*').to(Expr::Mul as fn(_, _) -> _),
            just('/').to(Expr::Div as fn(_, _) -> _),
        ))
        .padded_by(space.clone())
        .then(unary)
        .repeated(),
        |lhs, (op, rhs)| op(Box::new(lhs), Box::new(rhs)),
    );

    let add = mul.clone().foldl(
        choice((
            just('+').to(Expr::Add as fn(_, _) -> _),
            just('-').to(Expr::Sub as fn(_, _) -> _),
        ))
        .padded_by(space.clone())
        .then(mul)
        .repeated(),
        |lhs, (op, rhs)| op(Box::new(lhs), Box::new(rhs)),
    );

    let shift = add.clone().foldl(
        choice((
            just("<<").to(Expr::Shl as fn(_, _) -> _),
            just(">>").to(Expr::Shr as fn(_, _) -> _),
        ))
        .padded_by(space.clone())
        .then(add)
        .repeated(),
        |lhs, (op, rhs)| op(Box::new(lhs), Box::new(rhs)),
    );

    let bitwise = shift.clone().foldl(
        choice((
            just('&').to(Expr::And as fn(_, _) -> _),
            just('|').to(Expr::Or as fn(_, _) -> _),
            just('^').to(Expr::Xor as fn(_, _) -> _),
        ))
        .padded_by(space.clone())
        .then(shift)
        .repeated(),
        |lhs, (op, rhs)| op(Box::new(lhs), Box::new(rhs)),
    );

    expr.define(bitwise.boxed());

    let string = just('"')
        .ignore_then(none_of('"').repeated().collect::<String>())
        .then_ignore(just('"'))
        .or(just('\'')
            .ignore_then(none_of('\'').repeated().collect::<String>())
            .then_ignore(just('\'')));

    let arg = choice((
        reg.clone().map(Arg::Reg),
        string.map(Arg::String),
        just('#').ignore_then(expr.clone()).map(Arg::Expr),
        expr.clone().map(Arg::Expr),
    ));

    let args = arg.clone()
        .separated_by(just(',').padded_by(space.clone()))
        .collect::<Vec<_>>();

    // push/pop register lists may be wrapped in braces: `push {r1, r2}`
    let braced_args = args.clone().delimited_by(
        just('{').padded_by(space.clone()),
        just('}').padded_by(space.clone()),
    );

    // Memory operands may be bracketed: `[a]`, `[a + b]`, `[a - expr]` or `[expr]`.
    // They flatten to the comma form (`a, b`), so `ldr r1, [r2 + 4]` is `ldr r1, r2, 4`.
    let mem_operand = choice((
        reg.then(
            choice((
                just('+').padded_by(space.clone()).ignore_then(arg.clone()),
                just('-')
                    .padded_by(space.clone())
                    .ignore_then(just('#').or_not())
                    .ignore_then(expr.clone())
                    .map(|e| Arg::Expr(Expr::Neg(Box::new(e)))),
            ))
            .or_not(),
        )
        .map(|(r, b)| {
            let mut v = vec![Arg::Reg(r)];
            v.extend(b);
            v
        }),
        just('#').or_not().ignore_then(expr.clone()).map(|e| vec![Arg::Expr(e)]),
    ))
    .delimited_by(
        just('[').then(space.clone()),
        space.clone().then(just(']')),
    )
    .map(|v| (v, true));

    let operands = mem_operand
        .or(arg.clone().map(|a| (vec![a], false)))
        .separated_by(just(',').padded_by(space.clone()))
        .collect::<Vec<_>>();

    let instruction = ident()
        .map(|s: &str| s.to_string())
        .then_ignore(space.clone())
        .then(
            braced_args
                .map(|a| (a, false))
                .or(operands.map(|ops: Vec<(Vec<Arg>, bool)>| {
                    let bracketed = ops.iter().any(|(_, b)| *b);
                    (ops.into_iter().flat_map(|(a, _)| a).collect(), bracketed)
                })),
        )
        .validate(|(name, (args, bracketed)), e, emitter| {
            if bracketed && !matches!(name.as_str(), "ldr" | "str" | "ldrb" | "strb") {
                emitter.emit(Rich::custom(
                    e.span(),
                    format!("{}: [ ] operands are only for ldr/str/ldrb/strb", name),
                ));
            }
            Stmt::Instruction(Instruction { name, args })
        });

    let directive = just('.')
        .ignore_then(ident().map(|s: &str| s.to_string()))
        .then_ignore(space)
        .then(args)
        .map(|(name, args)| Stmt::Directive(name, args));

    let label = ident()
        .map(|s: &str| s.to_string())
        .then_ignore(just(':'))
        .map(Stmt::Label);

    let preprocessor_directive = just('#')
        .ignore_then(any().and_is(just('\n').not()).repeated())
        .ignored(); // Ignore # line directives for now in the parser output, or we could handle them.

    let stmt = choice((label, directive, instruction))
        .map_with(|stmt, e| (stmt, e.span()))
        .padded()
        .padded_by(comment.repeated())
        .boxed();

    stmt.repeated()
        .collect::<Vec<_>>()
        .padded()
        .padded_by(comment.repeated())
        .padded_by(preprocessor_directive.padded().repeated()) // rough handling
}
