mod condition;
mod dice;
mod encounter;

use std::env;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: initiative <command> [args]

Commands:
  add <name> <init|dice>   Add a combatant (e.g. 15 or d20+3)
  next                     Advance to the next turn
  prev                     Go back to the previous turn
  cond <name> <cond[:n]>   Apply a condition, optionally for n rounds
  show                     Display the current turn order
  help                     Show this message";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        None | Some("help") | Some("-h") | Some("--help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: unknown or unimplemented command '{other}'\n");
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}
