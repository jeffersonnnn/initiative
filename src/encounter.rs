//! Encounter state: combatants, turn order and round tracking.

use crate::condition::Condition;

/// A participant in combat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    pub conditions: Vec<Condition>,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Combatant { name: name.into(), initiative, conditions: Vec::new() }
    }

    /// Tick every condition and remove those that expired, returning them.
    fn tick_conditions(&mut self) -> Vec<Condition> {
        let mut expired = Vec::new();
        let mut remaining = Vec::with_capacity(self.conditions.len());
        for mut condition in self.conditions.drain(..) {
            if condition.tick() {
                expired.push(condition);
            } else {
                remaining.push(condition);
            }
        }
        self.conditions = remaining;
        expired
    }
}

/// Notice that a condition ran out on a combatant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    pub combatant: String,
    pub condition: String,
}

/// A combat encounter with an ordered list of combatants.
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
        Encounter { combatants: Vec::new(), current: 0, round: 1 }
    }

    pub fn combatants(&self) -> &[Combatant] {
        &self.combatants
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn current(&self) -> Option<&Combatant> {
        self.combatants.get(self.current)
    }

    /// Add a combatant, keeping turn order sorted by initiative (highest first).
    /// The currently acting combatant stays the same.
    pub fn add_combatant(&mut self, combatant: Combatant) {
        let acting = self.current().map(|c| c.name.clone());
        self.combatants.push(combatant);
        // Stable sort keeps insertion order for ties.
        self.combatants.sort_by(|a, b| b.initiative.cmp(&a.initiative));
        if let Some(name) = acting {
            if let Some(idx) = self.combatants.iter().position(|c| c.name == name) {
                self.current = idx;
            }
        }
    }

    fn find_mut(&mut self, name: &str) -> Option<&mut Combatant> {
        self.combatants.iter_mut().find(|c| c.name.eq_ignore_ascii_case(name))
    }

    /// Attach a condition to the named combatant.
    pub fn add_condition(&mut self, name: &str, condition: Condition) -> Result<(), String> {
        let combatant =
            self.find_mut(name).ok_or_else(|| format!("no combatant named '{}'", name))?;
        combatant.conditions.retain(|c| !c.name.eq_ignore_ascii_case(&condition.name));
        combatant.conditions.push(condition);
        Ok(())
    }

    /// Remove a condition by name from the named combatant.
    pub fn remove_condition(&mut self, name: &str, condition: &str) -> Result<(), String> {
        let combatant =
            self.find_mut(name).ok_or_else(|| format!("no combatant named '{}'", name))?;
        let before = combatant.conditions.len();
        combatant.conditions.retain(|c| !c.name.eq_ignore_ascii_case(condition));
        if combatant.conditions.len() == before {
            return Err(format!("'{}' does not have condition '{}'", combatant.name, condition));
        }
        Ok(())
    }

    /// End the current combatant's turn and advance to the next one.
    ///
    /// Timed conditions on the actor whose turn just ended are ticked down,
    /// and any that expire are returned so the caller can report them.
    pub fn next_turn(&mut self) -> Vec<Expired> {
        if self.combatants.is_empty() {
            return Vec::new();
        }
        let actor = &mut self.combatants[self.current];
        let expired = actor
            .tick_conditions()
            .into_iter()
            .map(|c| Expired { combatant: actor.name.clone(), condition: c.name })
            .collect();

        self.current += 1;
        if self.current >= self.combatants.len() {
            self.current = 0;
            self.round += 1;
        }
        expired
    }

    /// Step back to the previous combatant's turn.
    ///
    /// Note: conditions that already expired are not restored.
    pub fn prev_turn(&mut self) {
        if self.combatants.is_empty() {
            return;
        }
        if self.current == 0 {
            if self.round > 1 {
                self.round -= 1;
                self.current = self.combatants.len() - 1;
            }
        } else {
            self.current -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Encounter {
        let mut enc = Encounter::new();
        enc.add_combatant(Combatant::new("Goblin", 12));
        enc.add_combatant(Combatant::new("Aria", 18));
        enc.add_combatant(Combatant::new("Borin", 7));
        enc
    }

    #[test]
    fn sorts_by_initiative() {
        let enc = sample();
        let names: Vec<_> = enc.combatants().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Aria", "Goblin", "Borin"]);
    }

    #[test]
    fn next_turn_wraps_and_increments_round() {
        let mut enc = sample();
        enc.next_turn();
        enc.next_turn();
        enc.next_turn();
        assert_eq!(enc.round(), 2);
        assert_eq!(enc.current().unwrap().name, "Aria");
    }

    #[test]
    fn prev_turn_does_not_go_before_round_one() {
        let mut enc = sample();
        enc.prev_turn();
        assert_eq!(enc.round(), 1);
        assert_eq!(enc.current_index(), 0);
    }

    #[test]
    fn timed_condition_expires_at_end_of_owners_turn() {
        let mut enc = sample();
        enc.add_condition("goblin", Condition::new("stunned", Some(1))).unwrap();
        // Aria's turn ends: goblin's condition is untouched.
        assert!(enc.next_turn().is_empty());
        // Goblin's turn ends: stunned expires.
        let expired = enc.next_turn();
        assert_eq!(
            expired,
            vec![Expired { combatant: "Goblin".into(), condition: "stunned".into() }]
        );
        assert!(enc.combatants()[1].conditions.is_empty());
    }

    #[test]
    fn multi_round_condition_lasts() {
        let mut enc = sample();
        enc.add_condition("Aria", Condition::new("blessed", Some(2))).unwrap();
        assert!(enc.next_turn().is_empty());
        enc.next_turn();
        enc.next_turn();
        assert_eq!(enc.next_turn().len(), 1);
    }

    #[test]
    fn adding_combatant_keeps_current_actor() {
        let mut enc = sample();
        enc.next_turn();
        enc.add_combatant(Combatant::new("Zed", 20));
        assert_eq!(enc.current().unwrap().name, "Goblin");
    }

    #[test]
    fn unknown_combatant_errors() {
        let mut enc = sample();
        assert!(enc.add_condition("Nobody", Condition::new("x", None)).is_err());
        assert!(enc.remove_condition("Aria", "prone").is_err());
    }
}
