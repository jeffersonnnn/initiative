use std::fmt;

use serde::{Deserialize, Serialize};

/// A status effect attached to a combatant, optionally limited to a number of rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    /// Remaining rounds before the condition expires. `None` means it lasts
    /// until it is removed manually.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds_remaining: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionError {
    EmptyName,
    InvalidDuration(String),
    ZeroDuration,
}

impl fmt::Display for ConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConditionError::EmptyName => write!(f, "condition name cannot be empty"),
            ConditionError::InvalidDuration(raw) => {
                write!(f, "invalid condition duration '{}'", raw)
            }
            ConditionError::ZeroDuration => {
                write!(f, "condition duration must be at least 1 round")
            }
        }
    }
}

impl std::error::Error for ConditionError {}

impl Condition {
    /// Create a timed condition. A duration of zero is rejected because it
    /// would expire before ever taking effect.
    pub fn timed(name: &str, rounds: u32) -> Result<Self, ConditionError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ConditionError::EmptyName);
        }
        if rounds == 0 {
            return Err(ConditionError::ZeroDuration);
        }
        Ok(Condition {
            name: name.to_string(),
            rounds_remaining: Some(rounds),
        })
    }

    /// Create a condition that lasts until removed.
    pub fn indefinite(name: &str) -> Result<Self, ConditionError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ConditionError::EmptyName);
        }
        Ok(Condition {
            name: name.to_string(),
            rounds_remaining: None,
        })
    }

    /// Parse a condition from `name` or `name:rounds` (e.g. `stunned:2`).
    pub fn parse(input: &str) -> Result<Self, ConditionError> {
        match input.split_once(':') {
            Some((name, rounds)) => {
                let rounds = rounds.trim();
                let parsed = rounds
                    .parse::<u32>()
                    .map_err(|_| ConditionError::InvalidDuration(rounds.to_string()))?;
                Condition::timed(name, parsed)
            }
            None => Condition::indefinite(input),
        }
    }

    /// Advance the condition by one round. Returns `true` if it has expired.
    ///
    /// Uses saturating arithmetic so a condition that is somehow already at
    /// zero (e.g. loaded from a hand-edited save file) expires instead of
    /// wrapping around to `u32::MAX` and lingering forever.
    pub fn tick(&mut self) -> bool {
        match self.rounds_remaining.as_mut() {
            Some(rounds) => {
                *rounds = rounds.saturating_sub(1);
                *rounds == 0
            }
            None => false,
        }
    }

    pub fn is_expired(&self) -> bool {
        matches!(self.rounds_remaining, Some(0))
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.rounds_remaining {
            Some(1) => write!(f, "{} (1 round)", self.name),
            Some(n) => write!(f, "{} ({} rounds)", self.name, n),
            None => write!(f, "{}", self.name),
        }
    }
}

/// Tick every condition in the list, removing and returning those that expired.
pub fn tick_conditions(conditions: &mut Vec<Condition>) -> Vec<Condition> {
    let mut expired = Vec::new();
    let mut kept = Vec::with_capacity(conditions.len());
    for mut condition in conditions.drain(..) {
        if condition.is_expired() || condition.tick() {
            expired.push(condition);
        } else {
            kept.push(condition);
        }
    }
    *conditions = kept;
    expired
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timed_condition() {
        let c = Condition::parse("stunned:2").unwrap();
        assert_eq!(c.name, "stunned");
        assert_eq!(c.rounds_remaining, Some(2));
    }

    #[test]
    fn parses_with_whitespace() {
        let c = Condition::parse(" prone : 3 ").unwrap();
        assert_eq!(c.name, "prone");
        assert_eq!(c.rounds_remaining, Some(3));
    }

    #[test]
    fn parses_indefinite_condition() {
        let c = Condition::parse("blessed").unwrap();
        assert_eq!(c.rounds_remaining, None);
    }

    #[test]
    fn rejects_zero_duration() {
        assert_eq!(
            Condition::parse("stunned:0"),
            Err(ConditionError::ZeroDuration)
        );
    }

    #[test]
    fn rejects_bad_duration_and_empty_name() {
        assert!(matches!(
            Condition::parse("stunned:x"),
            Err(ConditionError::InvalidDuration(_))
        ));
        assert_eq!(Condition::parse(":2"), Err(ConditionError::EmptyName));
    }

    #[test]
    fn expires_after_exact_rounds() {
        let mut list = vec![Condition::timed("stunned", 2).unwrap()];
        assert!(tick_conditions(&mut list).is_empty());
        assert_eq!(list[0].rounds_remaining, Some(1));
        let expired = tick_conditions(&mut list);
        assert_eq!(expired.len(), 1);
        assert!(list.is_empty());
    }

    #[test]
    fn zero_round_condition_from_save_expires_instead_of_wrapping() {
        let mut list = vec![Condition {
            name: "dazed".to_string(),
            rounds_remaining: Some(0),
        }];
        let expired = tick_conditions(&mut list);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].rounds_remaining, Some(0));
        assert!(list.is_empty());
    }

    #[test]
    fn indefinite_never_expires() {
        let mut list = vec![Condition::indefinite("blessed").unwrap()];
        for _ in 0..10 {
            assert!(tick_conditions(&mut list).is_empty());
        }
        assert_eq!(list.len(), 1);
    }
}
