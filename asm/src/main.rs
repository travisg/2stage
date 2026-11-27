use chumsky::Parser as ChumskyParser;
use clap::Parser;
use std::io::Read;
use std::process::{Command, Stdio};

pub mod codegen;
pub mod isa;
pub mod parser;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input file (defaults to stdin if not provided)
    infile: Option<String>,

    /// Output binary
    #[arg(short, long)]
    out: Option<String>,

    /// Output hex file
    #[arg(short = 'x', long)]
    hex: Option<String>,

    /// Output hex file, alternate format (not strictly implemented yet)
    #[arg(short = 'X', long = "hex2")]
    hex2: Option<String>,

    /// Verbose output
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,
}

fn main() {
    let args = Args::parse();
    let verbose = args.verbose > 0;
    let trace_parser = args.verbose > 1;

    let mut code = codegen::Codegen::new(trace_parser);

    if verbose {
        println!("starting preprocessor");
    }

    let mut cpp_cmd = Command::new("cpp");
    cpp_cmd.arg("-nostdinc");
    // no line markers: the parser only skips them at the start of its input
    cpp_cmd.arg("-P");

    if let Some(infile) = &args.infile {
        cpp_cmd.arg(infile);
    } else {
        // We'll read stdin manually and pipe it in, or just not pass a file arg to cpp (it defaults to stdin)
    }

    cpp_cmd.stdout(Stdio::piped());

    let mut cpp_child = cpp_cmd.spawn().expect("failed to spawn cpp preprocessor");

    let mut preprocessed_asm = String::new();
    if let Some(mut stdout) = cpp_child.stdout.take() {
        stdout
            .read_to_string(&mut preprocessed_asm)
            .expect("failed to read from cpp stdout");
    }
    cpp_child.wait().expect("cpp failed to finish");

    let (stmts, parse_errs) = parser::parser()
        .parse(preprocessed_asm.as_str())
        .into_output_errors();

    if let Some(ref stmts) = stmts {
        if verbose {
            println!("processing fixups");
        }
        if let Err(e) = code.pass1(stmts.clone()) {
            eprintln!("Assembly Error (Pass 1): {}", e);
            std::process::exit(1);
        }

        if let Err(e) = code.handle_fixups() {
            eprintln!("Assembly Error (Pass 2): {}", e);
            std::process::exit(1);
        }

        if verbose {
            println!("dumping instructions/data:");
            for out in &code.output {
                println!("{:?}", out);
            }
        }

        if let Some(hex_path) = args.hex {
            if verbose {
                println!("outputting hex file");
            }
            code.output_hex(&hex_path)
                .expect("failed to write hex file");
        }

        if let Some(hex2_path) = args.hex2 {
            if verbose {
                println!("outputting hex2 file");
            }
            code.output_hex2(&hex2_path)
                .expect("failed to write hex2 file");
        }

        if let Some(out_path) = args.out {
            if verbose {
                println!("outputting binary");
            }
            code.output_binary(&out_path)
                .expect("failed to write binary file");
        }
    }

    if !parse_errs.is_empty() {
        if let Some(parsed_stmts) = stmts {
            println!("Parsed {} statements before error:", parsed_stmts.len());
            for (st, _) in parsed_stmts.iter().take(20) {
                println!("{:?}", st);
            }
        }
        for err in parse_errs {
            eprintln!("Parse error at {:?}: {}", err.span(), err);
        }
        std::process::exit(1);
    }
}
