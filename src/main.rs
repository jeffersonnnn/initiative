//! initiative: a tiny CLI turn-order tracker for tabletop RPG combat.
//!
//! Runs an interactive prompt where the GM can add combatants (with manual
//! or dice-rolled initiative), step through turns, apply timed conditions
//! that expire automatically, and save/load encounters as TOML files.

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};

const HIGHLIGHT: &str = "\x1b[1;33m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";

/// A temporary effect on a combatant, e.g. "stunned" for 2 rounds.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Condition {
    name: String,
    rounds_left: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Combatant {
    name: String,
    initiative: i32,
    #[serde(default)]
    conditions: Vec<Condition>,
}

/// Full state of a combat encounter. This is exactly what gets saved to TOML.
#[derive(Debug, Serialize, Deserialize)]
struct Encounter {
    #[serde(default = "first_round")]
    round: u32,
    /// Index into `combatants` of whoever is currently acting.
    #[serde(default)]
    turn: usize,
    #[serde(default)]
    combatants: Vec<Combatant>,
}

fn first_round() -> u32 {
    1
}

impl Default for Encounter {
    fn default() -> Self {
        Encounter {
            round: 1,
            turn: 0,
            combatants: Vec::new(),
        }
    }
}

/// Result of evaluating an initiative expression.
struct Roll {
    total: i32,
    dice: Option<String>,
    rolls: Vec<i32>,
    modifier: i32,
}

impl Roll {
    fn describe(&self) -> String {
        match &self.dice {
            None => format!("{}", self.total),
            Some(dice) => {
                let rolls: Vec<String> = self.rolls.iter().map(|r| r.to_string()).collect();
                let modifier = match self.modifier {
                    0 => String::new(),
                    m if m > 0 => format!(" +{}", m),
                    m => format!(" {}", m),
                };
                format!("{} ({}: [{}]{})", self.total, dice, rolls.join(", "), modifier)
            }
        }
    }
}

/// Parse either a plain number ("15") or dice notation ("d20+3", "2d6-1").
fn roll_initiative(expr: &str, rng: &mut impl Rng) -> Result<Roll, String> {
    let expr = expr.trim().to_lowercase();

    if let Ok(value) = expr.parse::<i32>() {
        return Ok(Roll {
            total: value,
            dice: None,
            rolls: Vec::new(),
            modifier: value,
        });
    }

    let bad = || format!("invalid initiative '{}' (try 15, d20+3 or 2d6-1)", expr);

    let (count_str, rest) = expr.split_once('d').ok_or_else(bad)?;
    let count: u32 = if count_str.is_empty() {
        1
    } else {
        count_str.parse().map_err(|_| bad())?
    };

    let (sides_str, modifier) = match rest.find(|c| c == '+' || c == '-') {
        Some(i) => {
            let m: i32 = rest[i..].parse().map_err(|_| bad())?;
            (&rest[..i], m)
        }
        None => (rest, 0),
    };
    let sides: u32 = sides_str.parse().map_err(|_| bad())?;

    if count == 0 || count > 100 || sides == 0 || sides > 1000 {
        return Err(format!("dice out of range in '{}'", expr));
    }

    let rolls: Vec<i32> = (0..count)
        .map(|_| rng.gen_range(1..=sides) as i32)
        .collect();
    let total = rolls.iter().sum::<i32>() + modifier;

    Ok(Roll {
        total,
        dice: Some(format!("{}d{}", count, sides)),
        rolls,
        modifier,
    })
}

impl Encounter {
    fn current_name(&self) -> Option<String> {
        self.combatants.get(self.turn).map(|c| c.name.clone())
    }

    /// Sort by initiative (highest first) while keeping the same actor current.
    /// The sort is stable, so ties keep their insertion order.
    fn sort(&mut self) {
        let current = self.current_name();
        self.combatants
            .sort_by(|a, b| b.initiative.cmp(&a.initiative));
        if let Some(name) = current {
            if let Some(i) = self.combatants.iter().position(|c| c.name == name) {
                self.turn = i;
            }
        }
    }

    fn add(&mut self, name: &str, initiative: i32) -> Result<(), String> {
        if self
            .combatants
            .iter()
            .any(|c| c.name.eq_ignore_ascii_case(name))
        {
            return Err(format!("'{}' is already in the encounter", name));
        }
        self.combatants.push(Combatant {
            name: name.to_string(),
            initiative,
            conditions: Vec::new(),
        });
        self.sort();
        Ok(())
    }

    fn remove(&mut self, index: usize) -> Combatant {
        let removed = self.combatants.remove(index);
        if index < self.turn {
            self.turn -= 1;
        }
        if self.turn >= self.combatants.len() {
            // The last actor in the round was removed; wrap to the top.
            self.turn = 0;
        }
        removed
    }

    /// Resolve a combatant by 1-based list number, exact name, or unique prefix.
    fn find(&self, who: &str) -> Result<usize, String> {
        if let Ok(n) = who.parse::<usize>() {
            if n >= 1 && n <= self.combatants.len() {
                return Ok(n - 1);
            }
            return Err(format!("no combatant #{}", n));
        }

        if let Some(i) = self
            .combatants
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(who))
        {
            return Ok(i);
        }

        let needle = who.to_lowercase();
        let matches: Vec<usize> = self
            .combatants
            .iter()
            .enumerate()
            .filter(|(_, c)| c.name.to_lowercase().starts_with(&needle))
            .map(|(i, _)| i)
            .collect();

        match matches.len() {
            1 => Ok(matches[0]),
            0 => Err(format!("no combatant matches '{}'", who)),
            _ => Err(format!("'{}' is ambiguous; use the list number", who)),
        }
    }

    /// End the current actor's turn: tick down their conditions, then advance.
    /// Returns messages for any conditions that expired.
    fn next_turn(&mut self) -> Vec<String> {
        let mut expired = Vec::new();
        if self.combatants.is_empty() {
            return expired;
        }

        let actor = &mut self.combatants[self.turn];
        for cond in actor.conditions.iter_mut() {
            cond.rounds_left = cond.rounds_left.saturating_sub(1);
            if cond.rounds_left == 0 {
                expired.push(format!("{} is no longer {}", actor.name, cond.name));
            }
        }
        actor.conditions.retain(|c| c.rounds_left > 0);

        self.turn += 1;
        if self.turn >= self.combatants.len() {
            self.turn = 0;
            self.round += 1;
        }
        expired
    }

    /// Step back one turn. Condition timers are not restored; this is meant
    /// for correcting an accidental `next`.
    fn prev_turn(&mut self) {
        if self.combatants.is_empty() {
            return;
        }
        if self.turn > 0 {
            self.turn -= 1;
        } else if self.round > 1 {
            self.round -= 1;
            self.turn = self.combatants.len() - 1;
        }
    }

    fn print(&self) {
        if self.combatants.is_empty() {
            println!("{}No combatants yet. Try: add Goblin d20+2{}", DIM, RESET);
            return;
        }
        println!("Round {}", self.round);
        for (i, c) in self.combatants.iter().enumerate() {
            let conds = if c.conditions.is_empty() {
                String::new()
            } else {
                let list: Vec<String> = c
                    .conditions
                    .iter()
                    .map(|k| format!("{} ({})", k.name, k.rounds_left))
                    .collect();
                format!("  [{}]", list.join(", "))
            };
            let line = format!("{:>2}. {:<20} {:>3}{}", i + 1, c.name, c.initiative, conds);
            if i == self.turn {
                println!("{}> {}{}", HIGHLIGHT, line, RESET);
            } else {
                println!("  {}", line);
            }
        }
    }

    fn announce(&self) {
        if let Some(name) = self.current_name() {
            println!("{}Round {}: {}'s turn{}", HIGHLIGHT, self.round, name, RESET);
        }
    }

    fn save(&self, path: &str) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| format!("cannot write {}: {}", path, e))
    }

    fn load(path: &str) -> Result<Encounter, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {}", path, e))?;
        let mut enc: Encounter =
            toml::from_str(&text).map_err(|e| format!("invalid encounter file: {}", e))?;
        if enc.round == 0 {
            enc.round = 1;
        }
        if enc.turn >= enc.combatants.len() {
            enc.turn = 0;
        }
        enc.sort();
        Ok(enc)
    }
}

const HELP: &str = "\
Commands:
  add <name...> <init>              add combatant (init: 15, d20+3, 2d6-1)
  rm <who>                          remove combatant
  cond <who> <condition> <rounds>   apply a timed condition
  uncond <who> <condition>          clear a condition early
  next | n                          advance to the next turn
  prev | p                          step back one turn
  list | ls                         show turn order
  reset                             restart at round 1
  save <file> | load <file>         persist encounter as TOML
  help | quit
<who> is a list number, a name, or a unique name prefix.";

/// Execute one command line. Returns false when the user wants to quit.
fn execute(line: &str, enc: &mut Encounter, rng: &mut impl Rng) -> Result<bool, String> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let Some((&cmd, args)) = tokens.split_first() else {
        return Ok(true);
    };

    match cmd.to_lowercase().as_str() {
        "add" | "a" => {
            if args.len() < 2 {
                return Err("usage: add <name...> <initiative>".into());
            }
            let (init_expr, name_parts) = args.split_last().unwrap();
            let name = name_parts.join(" ");
            let roll = roll_initiative(init_expr, rng)?;
            enc.add(&name, roll.total)?;
            if roll.dice.is_some() {
                println!("{} rolled {}", name, roll.describe());
            } else {
                println!("Added {} at {}", name, roll.total);
            }
        }
        "rm" | "remove" => {
            let who = args.join(" ");
            if who.is_empty() {
                return Err("usage: rm <who>".into());
            }
            let idx = enc.find(&who)?;
            let removed = enc.remove(idx);
            println!("Removed {}", removed.name);
        }
        "cond" | "c" => {
            if args.len() < 3 {
                return Err("usage: cond <who> <condition> <rounds>".into());
            }
            let idx = enc.find(args[0])?;
            let (rounds_str, cond_parts) = args[1..].split_last().unwrap();
            let rounds: u32 = rounds_str
                .parse()
                .ok()
                .filter(|r| *r > 0)
                .ok_or("rounds must be a positive number")?;
            let cond_name = cond_parts.join(" ");
            let target = &mut enc.combatants[idx];
            // Re-applying a condition refreshes its duration.
            target
                .conditions
                .retain(|c| !c.name.eq_ignore_ascii_case(&cond_name));
            target.conditions.push(Condition {
                name: cond_name.clone(),
                rounds_left: rounds,
            });
            println!("{} is {} for {} round(s)", target.name, cond_name, rounds);
        }
        "uncond" => {
            if args.len() < 2 {
                return Err("usage: uncond <who> <condition>".into());
            }
            let idx = enc.find(args[0])?;
            let cond_name = args[1..].join(" ");
            let target = &mut enc.combatants[idx];
            let before = target.conditions.len();
            target
                .conditions
                .retain(|c| !c.name.eq_ignore_ascii_case(&cond_name));
            if target.conditions.len() == before {
                return Err(format!("{} is not {}", target.name, cond_name));
            }
            println!("{} is no longer {}", target.name, cond_name);
        }
        "next" | "n" => {
            if enc.combatants.is_empty() {
                return Err("no combatants".into());
            }
            for msg in enc.next_turn() {
                println!("{}{}{}", DIM, msg, RESET);
            }
            enc.announce();
        }
        "prev" | "p" => {
            enc.prev_turn();
            enc.announce();
        }
        "list" | "ls" | "l" => enc.print(),
        "reset" => {
            enc.round = 1;
            enc.turn = 0;
            enc.announce();
        }
        "save" => {
            let path = args.first().ok_or("usage: save <file>")?;
            enc.save(path)?;
            println!("Saved to {}", path);
        }
        "load" => {
            let path = args.first().ok_or("usage: load <file>")?;
            *enc = Encounter::load(path)?;
            println!("Loaded {}", path);
            enc.print();
        }
        "help" | "h" | "?" => println!("{}", HELP),
        "quit" | "q" | "exit" => return Ok(false),
        other => return Err(format!("unknown command '{}' (type 'help')", other)),
    }
    Ok(true)
}

fn main() {
    let mut rng = rand::thread_rng();

    // Optional first argument: an encounter file to load on startup.
    let mut enc = match env::args().nth(1) {
        Some(path) => match Encounter::load(&path) {
            Ok(enc) => {
                println!("Loaded {}", path);
                enc
            }
            Err(e) => {
                eprintln!("error: {}", e);
                std::process::exit(1);
            }
        },
        None => Encounter::default(),
    };

    println!("initiative: type 'help' for commands");
    enc.print();

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("[round {}] > ", enc.round);
        let _ = io::stdout().flush();

        let line = match lines.next() {
            Some(Ok(line)) => line,
            _ => break, // EOF (Ctrl-D) or read error
        };

        match execute(&line, &mut enc, &mut rng) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => eprintln!("error: {}", e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_dice_initiative() {
        let mut rng = rand::thread_rng();
        assert_eq!(roll_initiative("15", &mut rng).unwrap().total, 15);
        for _ in 0..50 {
            let r = roll_initiative("d20+3", &mut rng).unwrap().total;
            assert!((4..=23).contains(&r));
            let r = roll_initiative("2d6-1", &mut rng).unwrap().total;
            assert!((1..=11).contains(&r));
        }
        assert!(roll_initiative("banana", &mut rng).is_err());
        assert!(roll_initiative("0d6", &mut rng).is_err());
    }

    #[test]
    fn sorts_and_keeps_current_actor() {
        let mut enc = Encounter::default();
        enc.add("Slow", 5).unwrap();
        enc.add("Fast", 20).unwrap();
        assert_eq!(enc.combatants[0].name, "Fast");
        enc.next_turn();
        assert_eq!(enc.current_name().unwrap(), "Slow");
        enc.add("Mid", 10).unwrap();
        assert_eq!(enc.current_name().unwrap(), "Slow");
    }

    #[test]
    fn conditions_expire_and_rounds_advance() {
        let mut enc = Encounter::default();
        enc.add("A", 10).unwrap();
        enc.add("B", 5).unwrap();
        enc.combatants[0].conditions.push(Condition {
            name: "stunned".into(),
            rounds_left: 2,
        });
        assert!(enc.next_turn().is_empty()); // A's turn ends: 1 left
        enc.next_turn(); // B's turn ends: round 2
        assert_eq!(enc.round, 2);
        let expired = enc.next_turn(); // A's turn ends again
        assert_eq!(expired.len(), 1);
        assert!(enc.combatants[0].conditions.is_empty());
    }

    #[test]
    fn toml_round_trip() {
        let mut enc = Encounter::default();
        enc.add("Aria", 17).unwrap();
        enc.combatants[0].conditions.push(Condition {
            name: "blessed".into(),
            rounds_left: 3,
        });
        let text = toml::to_string_pretty(&enc).unwrap();
        let back: Encounter = toml::from_str(&text).unwrap();
        assert_eq!(back.combatants[0].name, "Aria");
        assert_eq!(back.combatants[0].conditions[0].rounds_left, 3);
    }
}
