//! Encounter state: combatants, turn order, and round tracking.

use serde::{Deserialize, Serialize};

use crate::condition::Condition;
use crate::hp::HitPoints;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<HitPoints>,
}

impl Combatant {
    pub fn new(name: impl Into<String>, initiative: i32) -> Self {
        Combatant {
            name: name.into(),
            initiative,
            conditions: Vec::new(),
            hp: None,
        }
    }

    pub fn with_hp(mut self, max: i32) -> Self {
        self.hp = Some(HitPoints::new(max));
        self
    }

    /// Count down timed conditions, dropping any that have run out.
    fn tick_conditions(&mut self) -> Vec<String> {
        for condition in &mut self.conditions {
            condition.remaining = condition.remaining.saturating_sub(1);
        }
        let (expired, active): (Vec<_>, Vec<_>) =
            self.conditions.drain(..).partition(|c| c.remaining == 0);
        self.conditions = active;
        expired.into_iter().map(|c| c.name).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Encounter {
    #[serde(default)]
    pub combatants: Vec<Combatant>,
    #[serde(default)]
    pub current: usize,
    #[serde(default = "first_round")]
    pub round: u32,
}

fn first_round() -> u32 {
    1
}

impl Default for Encounter {
    fn default() -> Self {
        Encounter {
            combatants: Vec::new(),
            current: 0,
            round: first_round(),
        }
    }
}

impl Encounter {
    /// Insert a combatant, keeping the list sorted by descending initiative
    /// and leaving the current actor unchanged.
    pub fn add(&mut self, combatant: Combatant) {
        let active = self.current_name().map(str::to_owned);
        self.combatants.push(combatant);
        self.combatants
            .sort_by(|a, b| b.initiative.cmp(&a.initiative));
        if let Some(name) = active {
            if let Some(idx) = self.index_of(&name) {
                self.current = idx;
            }
        }
    }

    pub fn remove(&mut self, name: &str) -> Result<Combatant, String> {
        let idx = self
            .index_of(name)
            .ok_or_else(|| format!("no combatant named '{name}'"))?;
        let removed = self.combatants.remove(idx);
        if idx < self.current {
            self.current -= 1;
        }
        if self.current >= self.combatants.len() {
            self.current = 0;
        }
        Ok(removed)
    }

    /// Advance to the next turn. Returns the names of any conditions that
    /// expired on the outgoing actor.
    pub fn next(&mut self) -> Vec<String> {
        if self.combatants.is_empty() {
            return Vec::new();
        }
        let expired = self.combatants[self.current].tick_conditions();
        self.current += 1;
        if self.current >= self.combatants.len() {
            self.current = 0;
            self.round += 1;
        }
        expired
    }

    pub fn prev(&mut self) {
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

    pub fn current_name(&self) -> Option<&str> {
        self.combatants.get(self.current).map(|c| c.name.as_str())
    }

    pub fn find_mut(&mut self, name: &str) -> Result<&mut Combatant, String> {
        self.combatants
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("no combatant named '{name}'"))
    }

    pub fn add_condition(&mut self, name: &str, condition: Condition) -> Result<(), String> {
        self.find_mut(name)?.conditions.push(condition);
        Ok(())
    }

    pub fn set_hp(&mut self, name: &str, max: i32) -> Result<HitPoints, String> {
        let combatant = self.find_mut(name)?;
        let hp = HitPoints::new(max);
        combatant.hp = Some(hp);
        Ok(hp)
    }

    pub fn damage(&mut self, name: &str, amount: u32) -> Result<HitPoints, String> {
        let hp = self.hp_mut(name)?;
        hp.damage(amount);
        Ok(*hp)
    }

    pub fn heal(&mut self, name: &str, amount: u32) -> Result<HitPoints, String> {
        let hp = self.hp_mut(name)?;
        hp.heal(amount);
        Ok(*hp)
    }

    fn hp_mut(&mut self, name: &str) -> Result<&mut HitPoints, String> {
        let combatant = self.find_mut(name)?;
        let display = combatant.name.clone();
        combatant
            .hp
            .as_mut()
            .ok_or_else(|| format!("{display} has no hit points tracked (use `hp {display} <max>`)"))
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.combatants
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party() -> Encounter {
        let mut e = Encounter::default();
        e.add(Combatant::new("Aria", 15).with_hp(24));
        e.add(Combatant::new("Goblin", 12).with_hp(7));
        e.add(Combatant::new("Borin", 8));
        e
    }

    #[test]
    fn damage_and_heal_by_name() {
        let mut e = party();
        let hp = e.damage("goblin", 5).unwrap();
        assert_eq!(hp.current, 2);
        let hp = e.heal("Goblin", 10).unwrap();
        assert_eq!(hp.current, 7);
    }

    #[test]
    fn damage_without_hp_is_an_error() {
        let mut e = party();
        assert!(e.damage("Borin", 3).is_err());
        e.set_hp("Borin", 30).unwrap();
        assert_eq!(e.damage("Borin", 3).unwrap().current, 27);
    }

    #[test]
    fn adding_keeps_current_actor() {
        let mut e = party();
        e.next();
        assert_eq!(e.current_name(), Some("Goblin"));
        e.add(Combatant::new("Wolf", 20));
        assert_eq!(e.current_name(), Some("Goblin"));
    }
}
