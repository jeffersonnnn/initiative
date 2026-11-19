mod condition;
mod dice;
mod encounter;
mod hp;
mod storage;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use condition::Condition;
use encounter::{Combatant, Encounter};

const DEFAULT_STATE: &str = "encounter.toml";

const USAGE: &str = "\
usage: initiative <command> [args]

commands:
  add <name> <init|dice> [--hp <max>]  add a combatant (e.g. `add Goblin d20+2 --hp 7`)
  remove <name>                        remove a combatant
  next | prev                          move to the next/previous turn
  list                                 show turn order
  cond <name> <condition> <rounds>     apply a timed condition
  hp <name> <max>                      start tracking hit points
  damage <name> <amount>               subtract hit points
  heal <name> <amount>                 restore hit points
  save <file> | load <file>            export/import an encounter
  clear                                start a fresh encounter";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn state_path() -> PathBuf {
    env::var_os("INITIATIVE_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_STATE))
}

fn load_state(path: &Path) -> Result<Encounter, String> {
    if path.exists() {
        storage::load(path).map_err(|e| e.to_string())
    } else {
        Ok(Encounter::default())
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first() else {
        println!("{USAGE}");
        return Ok(());
    };
    let rest = &args[1..];
    let path = state_path();
    let mut encounter = load_state(&path)?;

    match command.as_str() {
        "add" => {
            let name = arg(rest, 0, "name")?;
            let initiative = parse_initiative(arg(rest, 1, "initiative")?)?;
            let mut combatant = Combatant::new(name, initiative);
            if let Some(max) = flag_value(rest, "--hp")? {
                combatant = combatant.with_hp(max);
            }
            println!("{name} rolls {initiative}");
            encounter.add(combatant);
        }
        "remove" => {
            let removed = encounter.remove(arg(rest, 0, "name")?)?;
            println!("removed {}", removed.name);
        }
        "next" => {
            let outgoing = encounter.current_name().map(str::to_owned);
            for expired in encounter.next() {
                if let Some(name) = &outgoing {
                    println!("{name} is no longer {expired}");
                }
            }
        }
        "prev" => encounter.prev(),
        "list" => {}
        "cond" => {
            let name = arg(rest, 0, "name")?;
            let condition = arg(rest, 1, "condition")?;
            let rounds = parse_number::<u32>(arg(rest, 2, "rounds")?, "rounds")?;
            encounter.add_condition(name, Condition::new(condition, rounds))?;
            println!("{name} is {condition} for {rounds} round(s)");
        }
        "hp" => {
            let name = arg(rest, 0, "name")?;
            let max = parse_number::<i32>(arg(rest, 1, "max")?, "max")?;
            let hp = encounter.set_hp(name, max)?;
            println!("{name}: {hp}");
        }
        "damage" | "dmg" => {
            let name = arg(rest, 0, "name")?;
            let amount = parse_number::<u32>(arg(rest, 1, "amount")?, "amount")?;
            let hp = encounter.damage(name, amount)?;
            println!("{name} takes {amount} damage: {hp}");
        }
        "heal" => {
            let name = arg(rest, 0, "name")?;
            let amount = parse_number::<u32>(arg(rest, 1, "amount")?, "amount")?;
            let hp = encounter.heal(name, amount)?;
            println!("{name} heals {amount}: {hp}");
        }
        "save" => {
            let target = PathBuf::from(arg(rest, 0, "file")?);
            storage::save(&encounter, &target).map_err(|e| e.to_string())?;
            println!("saved encounter to {}", target.display());
            return Ok(());
        }
        "load" => {
            let source = PathBuf::from(arg(rest, 0, "file")?);
            encounter = storage::load(&source).map_err(|e| e.to_string())?;
            println!("loaded encounter from {}", source.display());
        }
        "clear" => encounter = Encounter::default(),
        "help" | "-h" | "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        other => return Err(format!("unknown command '{other}'\n\n{USAGE}")),
    }

    storage::save(&encounter, &path).map_err(|e| e.to_string())?;
    print_order(&encounter);
    Ok(())
}

fn arg<'a>(args: &'a [String], idx: usize, what: &str) -> Result<&'a str, String> {
    args.get(idx)
        .map(String::as_str)
        .ok_or_else(|| format!("missing <{what}>"))
}

fn flag_value(args: &[String], flag: &str) -> Result<Option<i32>, String> {
    match args.iter().position(|a| a == flag) {
        None => Ok(None),
        Some(idx) => {
            let raw = args
                .get(idx + 1)
                .ok_or_else(|| format!("{flag} needs a value"))?;
            parse_number(raw, flag).map(Some)
        }
    }
}

fn parse_number<T: std::str::FromStr>(raw: &str, what: &str) -> Result<T, String> {
    raw.parse()
        .map_err(|_| format!("invalid {what}: '{raw}'"))
}

fn parse_initiative(raw: &str) -> Result<i32, String> {
    match raw.parse::<i32>() {
        Ok(value) => Ok(value),
        Err(_) => dice::roll(raw).map_err(|e| e.to_string()),
    }
}

fn print_order(encounter: &Encounter) {
    if encounter.combatants.is_empty() {
        println!("(no combatants)");
        return;
    }
    println!("Round {}", encounter.round);
    for (idx, c) in encounter.combatants.iter().enumerate() {
        let marker = if idx == encounter.current { ">" } else { " " };
        let mut line = format!("{marker} {:>3}  {}", c.initiative, c.name);
        if let Some(hp) = &c.hp {
            line.push_str(&format!("  {hp}"));
        }
        if !c.conditions.is_empty() {
            let conds: Vec<String> = c
                .conditions
                .iter()
                .map(|cond| format!("{} ({})", cond.name, cond.remaining))
                .collect();
            line.push_str(&format!("  [{}]", conds.join(", ")));
        }
        println!("{line}");
    }
}
