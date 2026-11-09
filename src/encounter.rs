use crate::condition::Condition;

#[derive(Debug, Clone)]
pub struct Combatant {
    pub name: String,
    pub initiative: i32,
    pub conditions: Vec<Condition>,
}

impl Combatant {
    pub fn new(name: &str, initiative: i32) -> Self {
        Combatant {
            name: name.to_string(),
            initiative,
            conditions: Vec::new(),
        }
    }
}

#[derive(Debug)]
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

    /// Rebuild an encounter from previously saved state. Turn order is
    /// re-sorted and the current index is clamped to a valid position.
    pub fn restore(mut combatants: Vec<Combatant>, round: u32, current: usize) -> Self {
        combatants.sort_by(|a, b| b.initiative.cmp(&a.initiative));
        let current = if current < combatants.len() { current } else { 0 };
        Encounter {
            combatants,
            current,
            round: round.max(1),
        }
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

    /// Insert a combatant, keeping order sorted by descending initiative.
    /// Ties keep insertion order. The current actor stays the same.
    pub fn add(&mut self, combatant: Combatant) {
        let pos = self
            .combatants
            .iter()
            .position(|c| c.initiative < combatant.initiative)
            .unwrap_or(self.combatants.len());
        if !self.combatants.is_empty() && pos <= self.current {
            self.current += 1;
        }
        self.combatants.insert(pos, combatant);
    }

    pub fn add_condition(&mut self, name: &str, condition: Condition) -> Result<(), String> {
        let target = self
            .combatants
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("no combatant named '{name}'"))?;
        target.conditions.push(condition);
        Ok(())
    }

    /// End the current actor's turn, ticking their conditions, and advance.
    /// Returns the names of any conditions that expired.
    pub fn next_turn(&mut self) -> Vec<String> {
        if self.combatants.is_empty() {
            return Vec::new();
        }

        let mut expired = Vec::new();
        let actor = &mut self.combatants[self.current];
        for cond in actor.conditions.iter_mut() {
            cond.tick();
        }
        actor.conditions.retain(|cond| {
            if cond.is_expired() {
                expired.push(cond.name.clone());
                false
            } else {
                true
            }
        });

        self.current += 1;
        if self.current >= self.combatants.len() {
            self.current = 0;
            self.round += 1;
        }
        expired
    }

    /// Step back one turn. Does not restore expired conditions.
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
