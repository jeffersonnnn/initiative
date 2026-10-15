//! Core encounter state: combatants and their turn order.

use std::cmp::Ordering;
use std::fmt;

/// A single participant in an encounter.
#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    /// Initiative modifier, used to break ties between equal rolls.
    pub modifier: i32,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Self { name: name.into(), initiative, modifier: 0 }
    }

    pub fn with_modifier(mut self, modifier: i32) -> Self {
        self.modifier = modifier;
        self
    }
}

impl fmt::Display for Combatant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:>3}  {}", self.initiative, self.name)
    }
}

/// Errors that can occur while manipulating an encounter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncounterError {
    EmptyName,
    DuplicateName(String),
}

impl fmt::Display for EncounterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncounterError::EmptyName => write!(f, "combatant name cannot be empty"),
            EncounterError::DuplicateName(name) => {
                write!(f, "a combatant named '{}' is already in the encounter", name)
            }
        }
    }
}

impl std::error::Error for EncounterError {}

/// An encounter holds combatants, always kept in turn order.
#[derive(Debug, Clone, Default)]
pub struct Encounter {
    combatants: Vec<Combatant>,
}

impl Encounter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a combatant and re-sorts the turn order.
    ///
    /// Names are compared case-insensitively to avoid accidental duplicates.
    pub fn add(&mut self, combatant: Combatant) -> Result<(), EncounterError> {
        let trimmed = combatant.name.trim();
        if trimmed.is_empty() {
            return Err(EncounterError::EmptyName);
        }
        if self.find(trimmed).is_some() {
            return Err(EncounterError::DuplicateName(trimmed.to_string()));
        }
        let combatant = Combatant { name: trimmed.to_string(), ..combatant };
        self.combatants.push(combatant);
        self.sort();
        Ok(())
    }

    /// Removes a combatant by name, returning it if present.
    pub fn remove(&mut self, name: &str) -> Option<Combatant> {
        let index = self
            .combatants
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name.trim()))?;
        Some(self.combatants.remove(index))
    }

    pub fn find(&self, name: &str) -> Option<&Combatant> {
        self.combatants.iter().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn combatants(&self) -> &[Combatant] {
        &self.combatants
    }

    pub fn len(&self) -> usize {
        self.combatants.len()
    }

    pub fn is_empty(&self) -> bool {
        self.combatants.is_empty()
    }

    /// Sorts by initiative (high first), then modifier (high first).
    /// The sort is stable, so remaining ties keep insertion order.
    fn sort(&mut self) {
        self.combatants.sort_by(turn_order);
    }
}

fn turn_order(a: &Combatant, b: &Combatant) -> Ordering {
    b.initiative
        .cmp(&a.initiative)
        .then_with(|| b.modifier.cmp(&a.modifier))
}

impl fmt::Display for Encounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.combatants.is_empty() {
            return writeln!(f, "(no combatants)");
        }
        for combatant in &self.combatants {
            writeln!(f, "{}", combatant)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(enc: &Encounter) -> Vec<&str> {
        enc.combatants().iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn sorts_by_initiative_descending() {
        let mut enc = Encounter::new();
        enc.add(Combatant::new("Goblin", 12)).unwrap();
        enc.add(Combatant::new("Fighter", 18)).unwrap();
        enc.add(Combatant::new("Wizard", 7)).unwrap();
        assert_eq!(names(&enc), vec!["Fighter", "Goblin", "Wizard"]);
    }

    #[test]
    fn breaks_ties_with_modifier_then_insertion_order() {
        let mut enc = Encounter::new();
        enc.add(Combatant::new("A", 10).with_modifier(1)).unwrap();
        enc.add(Combatant::new("B", 10).with_modifier(3)).unwrap();
        enc.add(Combatant::new("C", 10).with_modifier(1)).unwrap();
        assert_eq!(names(&enc), vec!["B", "A", "C"]);
    }

    #[test]
    fn rejects_duplicate_and_empty_names() {
        let mut enc = Encounter::new();
        enc.add(Combatant::new("Orc", 5)).unwrap();
        assert_eq!(
            enc.add(Combatant::new("orc", 9)),
            Err(EncounterError::DuplicateName("orc".to_string()))
        );
        assert_eq!(enc.add(Combatant::new("   ", 9)), Err(EncounterError::EmptyName));
        assert_eq!(enc.len(), 1);
    }

    #[test]
    fn removes_by_name() {
        let mut enc = Encounter::new();
        enc.add(Combatant::new("Rogue", 15)).unwrap();
        assert!(enc.remove("ROGUE").is_some());
        assert!(enc.is_empty());
        assert!(enc.remove("Rogue").is_none());
    }
}
