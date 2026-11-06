//! Encounter state: combatants, turn order, round counter and conditions.

use crate::condition::Condition;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    pub conditions: Vec<Condition>,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Combatant {
            name: name.into(),
            initiative,
            conditions: Vec::new(),
        }
    }

    /// Tick every condition, removing and returning the ones that expired.
    fn tick_conditions(&mut self) -> Vec<Condition> {
        let mut expired = Vec::new();
        self.conditions.retain_mut(|c| {
            if c.tick() {
                expired.push(c.clone());
                false
            } else {
                true
            }
        });
        expired
    }
}

impl fmt::Display for Combatant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:>3}  {}", self.initiative, self.name)?;
        if !self.conditions.is_empty() {
            let list: Vec<String> = self.conditions.iter().map(|c| c.to_string()).collect();
            write!(f, "  [{}]", list.join(", "))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncounterError {
    UnknownCombatant(String),
    UnknownCondition { combatant: String, condition: String },
    Empty,
}

impl fmt::Display for EncounterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncounterError::UnknownCombatant(n) => write!(f, "no combatant named '{}'", n),
            EncounterError::UnknownCondition { combatant, condition } => {
                write!(f, "{} is not affected by '{}'", combatant, condition)
            }
            EncounterError::Empty => write!(f, "the encounter has no combatants"),
        }
    }
}

impl std::error::Error for EncounterError {}

/// A condition that ran out while advancing the turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    pub combatant: String,
    pub condition: String,
}

/// Summary of what happened when the turn advanced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnChange {
    pub new_round: bool,
    pub expired: Vec<Expired>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encounter {
    combatants: Vec<Combatant>,
    current: usize,
    round: u32,
}

impl Default for Encounter {
    fn default() -> Self {
        Self::new()
    }
}

impl Encounter {
    pub fn new() -> Self {
        Encounter {
            combatants: Vec::new(),
            current: 0,
            round: 1,
        }
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn combatants(&self) -> &[Combatant] {
        &self.combatants
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn current(&self) -> Option<&Combatant> {
        self.combatants.get(self.current)
    }

    /// Add a combatant and keep the turn order sorted, without changing
    /// whose turn it currently is.
    pub fn add(&mut self, combatant: Combatant) {
        let active = self.current().map(|c| c.name.clone());
        self.combatants.push(combatant);
        // Stable sort keeps insertion order for ties.
        self.combatants.sort_by(|a, b| b.initiative.cmp(&a.initiative));
        if let Some(name) = active {
            if let Some(idx) = self.position(&name) {
                self.current = idx;
            }
        }
    }

    pub fn remove(&mut self, name: &str) -> Result<Combatant, EncounterError> {
        let idx = self
            .position(name)
            .ok_or_else(|| EncounterError::UnknownCombatant(name.to_string()))?;
        let removed = self.combatants.remove(idx);
        if idx < self.current {
            self.current -= 1;
        }
        if self.current >= self.combatants.len() {
            self.current = 0;
        }
        Ok(removed)
    }

    /// Attach a condition to a combatant. Re-applying a condition with the
    /// same name replaces the old one (refreshing its duration).
    pub fn add_condition(&mut self, name: &str, condition: Condition) -> Result<(), EncounterError> {
        let combatant = self.find_mut(name)?;
        combatant.conditions.retain(|c| c.name() != condition.name());
        combatant.conditions.push(condition);
        Ok(())
    }

    pub fn remove_condition(&mut self, name: &str, condition: &str) -> Result<Condition, EncounterError> {
        let combatant = self.find_mut(name)?;
        let wanted = condition.trim().to_lowercase();
        let idx = combatant
            .conditions
            .iter()
            .position(|c| c.name() == wanted)
            .ok_or_else(|| EncounterError::UnknownCondition {
                combatant: combatant.name.clone(),
                condition: condition.to_string(),
            })?;
        Ok(combatant.conditions.remove(idx))
    }

    /// End the current combatant's turn and move to the next one.
    ///
    /// Timed conditions on the combatant whose turn is ending count down by
    /// one round; any that reach zero are removed and reported.
    pub fn next_turn(&mut self) -> Result<TurnChange, EncounterError> {
        if self.combatants.is_empty() {
            return Err(EncounterError::Empty);
        }
        let mut change = TurnChange::default();

        let ending = &mut self.combatants[self.current];
        let who = ending.name.clone();
        for c in ending.tick_conditions() {
            change.expired.push(Expired {
                combatant: who.clone(),
                condition: c.name().to_string(),
            });
        }

        self.current += 1;
        if self.current >= self.combatants.len() {
            self.current = 0;
            self.round += 1;
            change.new_round = true;
        }
        Ok(change)
    }

    /// Step back to the previous turn. This only moves the turn pointer;
    /// conditions that already expired are not restored.
    pub fn prev_turn(&mut self) -> Result<(), EncounterError> {
        if self.combatants.is_empty() {
            return Err(EncounterError::Empty);
        }
        if self.current == 0 {
            if self.round > 1 {
                self.round -= 1;
                self.current = self.combatants.len() - 1;
            }
        } else {
            self.current -= 1;
        }
        Ok(())
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.combatants
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
    }

    fn find_mut(&mut self, name: &str) -> Result<&mut Combatant, EncounterError> {
        match self.position(name) {
            Some(idx) => Ok(&mut self.combatants[idx]),
            None => Err(EncounterError::UnknownCombatant(name.to_string())),
        }
    }
}

impl fmt::Display for Encounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Round {}", self.round)?;
        for (i, c) in self.combatants.iter().enumerate() {
            let marker = if i == self.current { ">" } else { " " };
            writeln!(f, "{} {}", marker, c)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Encounter {
        let mut e = Encounter::new();
        e.add(Combatant::new("Goblin", 12));
        e.add(Combatant::new("Aria", 18));
        e.add(Combatant::new("Borin", 7));
        e
    }

    #[test]
    fn sorted_by_initiative() {
        let e = sample();
        let names: Vec<&str> = e.combatants().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Aria", "Goblin", "Borin"]);
    }

    #[test]
    fn adding_keeps_current_actor() {
        let mut e = sample();
        e.next_turn().unwrap(); // Goblin's turn
        e.add(Combatant::new("Wolf", 20));
        assert_eq!(e.current().unwrap().name, "Goblin");
    }

    #[test]
    fn timed_condition_expires_after_its_rounds() {
        let mut e = sample();
        e.add_condition("goblin", Condition::timed("stunned", 2)).unwrap();

        // Round 1: Aria -> Goblin -> Borin
        assert!(e.next_turn().unwrap().expired.is_empty());
        assert!(e.next_turn().unwrap().expired.is_empty()); // goblin: 1 left
        assert!(e.next_turn().unwrap().new_round);

        // Round 2
        e.next_turn().unwrap(); // Aria ends
        let change = e.next_turn().unwrap(); // Goblin ends
        assert_eq!(
            change.expired,
            vec![Expired {
                combatant: "Goblin".into(),
                condition: "stunned".into()
            }]
        );
        assert!(e.combatants()[1].conditions.is_empty());
    }

    #[test]
    fn reapplying_refreshes_duration() {
        let mut e = sample();
        e.add_condition("Aria", Condition::timed("blessed", 1)).unwrap();
        e.add_condition("Aria", Condition::timed("blessed", 3)).unwrap();
        let aria = &e.combatants()[0];
        assert_eq!(aria.conditions.len(), 1);
        assert_eq!(aria.conditions[0], Condition::timed("blessed", 3));
    }

    #[test]
    fn remove_condition_reports_unknown() {
        let mut e = sample();
        assert!(matches!(
            e.remove_condition("Aria", "prone"),
            Err(EncounterError::UnknownCondition { .. })
        ));
        e.add_condition("Aria", Condition::indefinite("prone")).unwrap();
        assert!(e.remove_condition("aria", "Prone").is_ok());
    }

    #[test]
    fn prev_turn_wraps_round() {
        let mut e = sample();
        for _ in 0..3 {
            e.next_turn().unwrap();
        }
        assert_eq!(e.round(), 2);
        e.prev_turn().unwrap();
        assert_eq!(e.round(), 1);
        assert_eq!(e.current().unwrap().name, "Borin");
    }
}
