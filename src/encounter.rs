use std::fmt;

use crate::condition::Condition;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    pub conditions: Vec<Condition>,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Self { name: name.into(), initiative, conditions: Vec::new() }
    }
}

/// A condition that wore off, along with who it was attached to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    pub combatant: String,
    pub condition: String,
}

/// What happened when the turn advanced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TurnReport {
    pub new_round: bool,
    pub expired: Vec<Expired>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncounterError {
    UnknownCombatant(String),
    UnknownCondition { combatant: String, condition: String },
}

impl fmt::Display for EncounterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncounterError::UnknownCombatant(name) => write!(f, "no combatant named '{}'", name),
            EncounterError::UnknownCondition { combatant, condition } => {
                write!(f, "{} is not affected by '{}'", combatant, condition)
            }
        }
    }
}

impl std::error::Error for EncounterError {}

#[derive(Debug, Clone, Default)]
pub struct Encounter {
    combatants: Vec<Combatant>,
    current: usize,
    round: u32,
}

impl Encounter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn combatants(&self) -> &[Combatant] {
        &self.combatants
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn has_started(&self) -> bool {
        self.round > 0
    }

    pub fn current(&self) -> Option<&Combatant> {
        if self.has_started() {
            self.combatants.get(self.current)
        } else {
            None
        }
    }

    /// Insert a combatant in initiative order (highest first). Ties keep
    /// insertion order, and the current actor stays the same.
    pub fn add(&mut self, combatant: Combatant) {
        let index = self
            .combatants
            .iter()
            .position(|c| c.initiative < combatant.initiative)
            .unwrap_or(self.combatants.len());

        if self.has_started() && index <= self.current && !self.combatants.is_empty() {
            self.current += 1;
        }
        self.combatants.insert(index, combatant);
    }

    pub fn remove(&mut self, name: &str) -> Result<Combatant, EncounterError> {
        let index = self.index_of(name)?;
        let removed = self.combatants.remove(index);

        if index < self.current {
            self.current -= 1;
        }
        if self.current >= self.combatants.len() {
            self.current = 0;
        }
        Ok(removed)
    }

    pub fn apply_condition(&mut self, name: &str, condition: Condition) -> Result<(), EncounterError> {
        let index = self.index_of(name)?;
        let conditions = &mut self.combatants[index].conditions;

        // Reapplying a condition refreshes it instead of stacking duplicates.
        conditions.retain(|c| !c.name.eq_ignore_ascii_case(&condition.name));
        conditions.push(condition);
        Ok(())
    }

    pub fn remove_condition(&mut self, name: &str, condition: &str) -> Result<Condition, EncounterError> {
        let index = self.index_of(name)?;
        let combatant = &mut self.combatants[index];
        let pos = combatant
            .conditions
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(condition))
            .ok_or_else(|| EncounterError::UnknownCondition {
                combatant: combatant.name.clone(),
                condition: condition.to_string(),
            })?;
        Ok(combatant.conditions.remove(pos))
    }

    /// Advance to the next combatant. Timed conditions on the actor whose
    /// turn is ending count down by one and are removed once they run out.
    /// Returns `None` if there is nobody in the encounter.
    pub fn next_turn(&mut self) -> Option<TurnReport> {
        if self.combatants.is_empty() {
            return None;
        }

        if !self.has_started() {
            self.round = 1;
            self.current = 0;
            return Some(TurnReport { new_round: true, expired: Vec::new() });
        }

        let expired = self.tick_conditions(self.current);

        self.current += 1;
        let new_round = self.current >= self.combatants.len();
        if new_round {
            self.current = 0;
            self.round += 1;
        }

        Some(TurnReport { new_round, expired })
    }

    /// Step back one turn. This only moves the pointer; expired conditions
    /// are not restored, so it is meant for fixing a mis-click.
    pub fn prev_turn(&mut self) -> bool {
        if !self.has_started() || self.combatants.is_empty() {
            return false;
        }
        if self.current == 0 {
            if self.round <= 1 {
                return false;
            }
            self.round -= 1;
            self.current = self.combatants.len() - 1;
        } else {
            self.current -= 1;
        }
        true
    }

    fn tick_conditions(&mut self, index: usize) -> Vec<Expired> {
        let combatant = &mut self.combatants[index];
        let mut expired = Vec::new();

        for condition in combatant.conditions.iter_mut() {
            if condition.tick() {
                expired.push(Expired {
                    combatant: combatant.name.clone(),
                    condition: condition.name.clone(),
                });
            }
        }
        combatant.conditions.retain(|c| !c.is_expired());
        expired
    }

    fn index_of(&self, name: &str) -> Result<usize, EncounterError> {
        self.combatants
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| EncounterError::UnknownCombatant(name.to_string()))
    }
}

impl fmt::Display for Encounter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.combatants.is_empty() {
            return writeln!(f, "(no combatants)");
        }
        if self.has_started() {
            writeln!(f, "Round {}", self.round)?;
        } else {
            writeln!(f, "Not started")?;
        }

        for (i, c) in self.combatants.iter().enumerate() {
            let marker = if self.has_started() && i == self.current { ">" } else { " " };
            write!(f, "{} {:>3}  {}", marker, c.initiative, c.name)?;
            if !c.conditions.is_empty() {
                let list: Vec<String> = c.conditions.iter().map(|x| x.to_string()).collect();
                write!(f, "  [{}]", list.join(", "))?;
            }
            writeln!(f)?;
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
    fn sorts_by_initiative() {
        let e = sample();
        let names: Vec<_> = e.combatants().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Aria", "Goblin", "Borin"]);
    }

    #[test]
    fn timed_condition_expires_after_its_rounds() {
        let mut e = sample();
        e.next_turn(); // round 1, Aria
        e.apply_condition("goblin", Condition::timed("stunned", 2)).unwrap();

        e.next_turn(); // Goblin's turn
        let r = e.next_turn().unwrap(); // Goblin's turn ends: 1 left
        assert!(r.expired.is_empty());

        e.next_turn(); // round 2, Aria
        e.next_turn(); // Goblin
        let r = e.next_turn().unwrap(); // Goblin's turn ends: expired
        assert_eq!(
            r.expired,
            vec![Expired { combatant: "Goblin".into(), condition: "stunned".into() }]
        );
        assert!(e.combatants()[1].conditions.is_empty());
    }

    #[test]
    fn indefinite_conditions_stay() {
        let mut e = sample();
        e.next_turn();
        e.apply_condition("Aria", Condition::indefinite("prone")).unwrap();
        for _ in 0..9 {
            e.next_turn();
        }
        assert_eq!(e.combatants()[0].conditions.len(), 1);
    }

    #[test]
    fn round_counter_wraps() {
        let mut e = sample();
        e.next_turn();
        e.next_turn();
        e.next_turn();
        let r = e.next_turn().unwrap();
        assert!(r.new_round);
        assert_eq!(e.round(), 2);
        assert_eq!(e.current().unwrap().name, "Aria");
        assert!(e.prev_turn());
        assert_eq!(e.round(), 1);
        assert_eq!(e.current().unwrap().name, "Borin");
    }

    #[test]
    fn adding_mid_combat_keeps_current_actor() {
        let mut e = sample();
        e.next_turn();
        e.next_turn(); // Goblin
        e.add(Combatant::new("Wolf", 20));
        assert_eq!(e.current().unwrap().name, "Goblin");
    }

    #[test]
    fn unknown_names_are_errors() {
        let mut e = sample();
        assert!(e.apply_condition("Nobody", Condition::indefinite("x")).is_err());
        assert!(e.remove_condition("Aria", "stunned").is_err());
    }
}
