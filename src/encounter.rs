use crate::condition::Condition;

#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    pub conditions: Vec<Condition>,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Combatant { name: name.into(), initiative, conditions: Vec::new() }
    }

    /// Ticks every condition once and returns those that expired.
    fn tick_conditions(&mut self) -> Vec<Condition> {
        let mut expired = Vec::new();
        let mut kept = Vec::with_capacity(self.conditions.len());
        for mut cond in self.conditions.drain(..) {
            if cond.tick() {
                expired.push(cond);
            } else {
                kept.push(cond);
            }
        }
        self.conditions = kept;
        expired
    }
}

/// A condition that ran out, along with who it belonged to.
#[derive(Debug, Clone, PartialEq)]
pub struct Expired {
    pub combatant: String,
    pub condition: String,
}

#[derive(Debug, Default)]
pub struct Encounter {
    pub combatants: Vec<Combatant>,
    pub current: usize,
    pub round: u32,
}

impl Encounter {
    pub fn new() -> Self {
        Encounter { combatants: Vec::new(), current: 0, round: 1 }
    }

    /// Adds a combatant and re-sorts the turn order, keeping the
    /// current actor's turn intact.
    pub fn add(&mut self, name: impl Into<String>, initiative: i32) {
        let active = self.current().map(|c| c.name.clone());
        self.combatants.push(Combatant::new(name, initiative));
        // Stable sort keeps insertion order for ties.
        self.combatants.sort_by(|a, b| b.initiative.cmp(&a.initiative));
        if let Some(active) = active {
            if let Some(idx) = self.index_of(&active) {
                self.current = idx;
            }
        }
    }

    pub fn current(&self) -> Option<&Combatant> {
        self.combatants.get(self.current)
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.combatants.iter().position(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn add_condition(&mut self, target: &str, condition: Condition) -> Result<(), String> {
        let idx = self.index_of(target).ok_or_else(|| format!("no combatant named '{}'", target))?;
        self.combatants[idx].conditions.push(condition);
        Ok(())
    }

    pub fn remove_condition(&mut self, target: &str, condition: &str) -> Result<(), String> {
        let idx = self.index_of(target).ok_or_else(|| format!("no combatant named '{}'", target))?;
        let conds = &mut self.combatants[idx].conditions;
        let before = conds.len();
        conds.retain(|c| !c.name.eq_ignore_ascii_case(condition));
        if conds.len() == before {
            return Err(format!("'{}' is not {}", target, condition));
        }
        Ok(())
    }

    /// Ends the current actor's turn and moves to the next one.
    ///
    /// Conditions on the outgoing actor tick down at the end of their turn,
    /// so "stunned for 2 rounds" lasts through two of that actor's turns.
    /// Returns any conditions that expired as a result.
    pub fn next_turn(&mut self) -> Vec<Expired> {
        if self.combatants.is_empty() {
            return Vec::new();
        }
        let actor = &mut self.combatants[self.current];
        let name = actor.name.clone();
        let expired = actor
            .tick_conditions()
            .into_iter()
            .map(|c| Expired { combatant: name.clone(), condition: c.name })
            .collect();

        self.current += 1;
        if self.current >= self.combatants.len() {
            self.current = 0;
            self.round += 1;
        }
        expired
    }

    /// Steps back one turn. Expired conditions are not restored.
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
        let mut e = Encounter::new();
        e.add("Goblin", 12);
        e.add("Aria", 18);
        e.add("Borin", 7);
        e
    }

    #[test]
    fn sorts_by_initiative_descending() {
        let e = sample();
        let names: Vec<_> = e.combatants.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["Aria", "Goblin", "Borin"]);
    }

    #[test]
    fn next_turn_wraps_and_increments_round() {
        let mut e = sample();
        e.next_turn();
        e.next_turn();
        e.next_turn();
        assert_eq!(e.round, 2);
        assert_eq!(e.current().unwrap().name, "Aria");
    }

    #[test]
    fn timed_condition_expires_after_actor_turns() {
        let mut e = sample();
        e.add_condition("aria", Condition::timed("stunned", 2)).unwrap();

        // Round 1: Aria's turn ends, 1 round left.
        assert!(e.next_turn().is_empty());
        e.next_turn();
        e.next_turn();

        // Round 2: Aria's turn ends, condition expires.
        let expired = e.next_turn();
        assert_eq!(
            expired,
            vec![Expired { combatant: "Aria".into(), condition: "stunned".into() }]
        );
        assert!(e.combatants[0].conditions.is_empty());
    }

    #[test]
    fn prev_turn_does_not_go_before_round_one() {
        let mut e = sample();
        e.prev_turn();
        assert_eq!(e.round, 1);
        assert_eq!(e.current, 0);
    }

    #[test]
    fn remove_condition_reports_missing() {
        let mut e = sample();
        assert!(e.remove_condition("Borin", "prone").is_err());
        e.add_condition("Borin", Condition::indefinite("prone")).unwrap();
        assert!(e.remove_condition("Borin", "PRONE").is_ok());
    }
}
