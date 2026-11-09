mod condition;
mod dice;
mod encounter;
mod storage;

use std::env;
use std::path::{Path, PathBuf};
use std::process;

use condition::Condition;
use encounter::{Combatant, Encounter};

const DEFAULT_STATE: &str = "encounter.toml";

fn usage() -> &'static str {
    "usage: initiative [--file PATH] <command>\n\n\
commands:\n\
  add NAME INIT        add a combatant (INIT is a number or dice, e.g. d20+3)\n\
  next                 advance to the next turn\n\
  prev                 go back one turn\n\
  cond NAME COND N     apply condition COND to NAME for N rounds\n\
  show                 print the turn order\n\
  save PATH            save the current encounter to PATH\n\
  load PATH            load an encounter from PATH as the current one\n\
  reset                start a fresh encounter"
}

fn load_state(path: &Path) -> Result<Encounter, String> {
    if path.exists() {
        storage::load(path)
    } else {
        Ok(Encounter::new())
    }
}

fn parse_initiative(arg: &str) -> Result<i32, String> {
    match arg.parse::<i32>() {
        Ok(n) => Ok(n),
        Err(_) => dice::roll(arg),
    }
}

fn show(enc: &Encounter) {
    println!("Round {}", enc.round());
    if enc.combatants().is_empty() {
        println!("  (no combatants)");
        return;
    }
    for (i, c) in enc.combatants().iter().enumerate() {
        let marker = if i == enc.current_index() { ">" } else { " " };
        let conds: Vec<String> = c
            .conditions
            .iter()
            .map(|cond| format!("{} ({})", cond.name, cond.rounds_left))
            .collect();
        if conds.is_empty() {
            println!("{marker} {:>3}  {}", c.initiative, c.name);
        } else {
            println!("{marker} {:>3}  {}  [{}]", c.initiative, c.name, conds.join(", "));
        }
    }
}

fn run(mut args: Vec<String>) -> Result<(), String> {
    let mut state_path = PathBuf::from(DEFAULT_STATE);
    if args.first().map(String::as_str) == Some("--file") {
        if args.len() < 2 {
            return Err("--file requires a path".into());
        }
        state_path = PathBuf::from(args.remove(1));
        args.remove(0);
    }

    let cmd = args.first().ok_or_else(|| usage().to_string())?.clone();
    let rest = &args[1..];
    let mut enc = load_state(&state_path)?;

    match (cmd.as_str(), rest) {
        ("add", [name, init]) => {
            let value = parse_initiative(init)?;
            enc.add(Combatant::new(name, value));
            println!("Added {name} with initiative {value}");
        }
        ("next", []) => {
            for cond in enc.next_turn() {
                println!("Condition expired: {cond}");
            }
        }
        ("prev", []) => enc.prev_turn(),
        ("cond", [name, cond, rounds]) => {
            let rounds: u32 = rounds
                .parse()
                .map_err(|_| format!("invalid round count '{rounds}'"))?;
            enc.add_condition(name, Condition::new(cond, rounds))?;
            println!("{name} is {cond} for {rounds} round(s)");
        }
        ("show", []) => {}
        ("save", [path]) => {
            storage::save(&enc, Path::new(path))?;
            println!("Saved encounter to {path}");
        }
        ("load", [path]) => {
            enc = storage::load(Path::new(path))?;
            println!("Loaded encounter from {path}");
        }
        ("reset", []) => enc = Encounter::new(),
        _ => return Err(usage().to_string()),
    }

    storage::save(&enc, &state_path)?;
    show(&enc);
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(msg) = run(args) {
        eprintln!("{msg}");
        process::exit(1);
    }
}
