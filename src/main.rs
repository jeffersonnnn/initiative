mod dice;
mod encounter;

use std::env;
use std::process;

use encounter::{Combatant, Encounter};

const USAGE: &str = "\
Usage: initiative order <NAME=INIT[:MOD]>...

Examples:
  initiative order Fighter=18 Goblin=12:2 Wizard=7";

fn parse_combatant(arg: &str) -> Result<Combatant, String> {
    let (name, rest) = arg
        .split_once('=')
        .ok_or_else(|| format!("expected NAME=INIT, got '{}'", arg))?;

    let (init_str, mod_str) = match rest.split_once(':') {
        Some((init, modifier)) => (init, Some(modifier)),
        None => (rest, None),
    };

    let initiative: i32 = init_str
        .trim()
        .parse()
        .map_err(|_| format!("invalid initiative '{}' for '{}'", init_str, name))?;

    let modifier: i32 = match mod_str {
        Some(m) => m
            .trim()
            .parse()
            .map_err(|_| format!("invalid modifier '{}' for '{}'", m, name))?,
        None => 0,
    };

    Ok(Combatant::new(name, initiative).with_modifier(modifier))
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("order") => {
            let mut encounter = Encounter::new();
            for arg in &args[1..] {
                let combatant = parse_combatant(arg)?;
                encounter.add(combatant).map_err(|e| e.to_string())?;
            }
            print!("{}", encounter);
            Ok(())
        }
        Some("help") | Some("-h") | Some("--help") | None => {
            println!("{}", USAGE);
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{}'\n\n{}", other, USAGE)),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(message) = run(&args) {
        eprintln!("error: {}", message);
        process::exit(1);
    }
}
