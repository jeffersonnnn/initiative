mod dice;

use std::env;
use std::process::ExitCode;

use dice::{DiceExpr, XorShift};

fn print_usage() {
    eprintln!("initiative - a tiny turn-order tracker for tabletop combat");
    eprintln!();
    eprintln!("USAGE:");
    eprintln!("    initiative roll <DICE>    Roll a dice expression (e.g. d20+3)");
    eprintln!("    initiative help           Show this message");
}

fn cmd_roll(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("roll requires a dice expression, e.g. `initiative roll d20+3`".into());
    }
    // Allow `roll d20 + 3` as well as `roll d20+3`.
    let input = args.join("");
    let expr: DiceExpr = input.parse().map_err(|e| format!("{}", e))?;
    let mut rng = XorShift::from_time();
    let roll = expr.roll_with(&mut rng);
    println!("{}", roll);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    let result = match args.first().map(String::as_str) {
        Some("roll") => cmd_roll(&args[1..]),
        Some("help") | Some("-h") | Some("--help") | None => {
            print_usage();
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{}'", other)),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {}", msg);
            ExitCode::FAILURE
        }
    }
}
