//! Timed and indefinite conditions attached to combatants.
//!
//! A condition such as `stunned:2` lasts for two of its owner's turns. The
//! remaining duration is decremented when the owner's turn *ends*. The
//! condition is removed once the counter reaches zero. That way, "stunned for
//! 2 rounds" really covers two full turns.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    /// Remaining rounds, or `None` for a condition that lasts until removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u32>,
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
            ConditionError::InvalidDuration(s) => {
                write!(f, "invalid condition duration '{}'", s)
            }
            ConditionError::ZeroDuration => {
                write!(f, "condition duration must be at least 1 round")
            }
        }
    }
}

impl std::error::Error for ConditionError {}

impl Condition {
    pub fn new(name: impl Into<String>, rounds: Option<u32>) -> Self {
        Condition {
            name: name.into(),
            rounds,
        }
    }

    /// Parse a condition spec like `stunned`, `stunned:2` or `stunned 2`.
    pub fn parse(spec: &str) -> Result<Self, ConditionError> {
        let spec = spec.trim();
        let (name, dur) = match spec.split_once(|c| c == ':' || c == ' ') {
            Some((n, d)) => (n.trim(), Some(d.trim())),
            None => (spec, None),
        };

        if name.is_empty() {
            return Err(ConditionError::EmptyName);
        }

        let rounds = match dur {
            None | Some("") => None,
            Some(d) => {
                let n: u32 = d
                    .parse()
                    .map_err(|_| ConditionError::InvalidDuration(d.to_string()))?;
                if n == 0 {
                    return Err(ConditionError::ZeroDuration);
                }
                Some(n)
            }
        };

        Ok(Condition::new(name.to_lowercase(), rounds))
    }

    /// Advance the condition by one of its owner's turns.
    ///
    /// Returns `true` if the condition has now expired. Indefinite
    /// conditions never expire on their own. A zero duration (e.g. from a
    /// hand-edited TOML file) is treated as already expired instead of
    /// underflowing.
    pub fn tick(&mut self) -> bool {
        match self.rounds.as_mut() {
            None => false,
            Some(r) => {
                *r = r.saturating_sub(1);
                *r == 0
            }
        }
    }

    pub fn is_expired(&self) -> bool {
        matches!(self.rounds, Some(0))
    }
}

/// Tick every condition in the list, removing and returning those that
/// expired.
pub fn tick_all(conditions: &mut Vec<Condition>) -> Vec<Condition> {
    let mut expired = Vec::new();
    let mut kept = Vec::with_capacity(conditions.len());
    for mut c in conditions.drain(..) {
        if c.tick() {
            expired.push(c);
        } else {
            kept.push(c);
        }
    }
    *conditions = kept;
    expired
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.rounds {
            Some(1) => write!(f, "{} (1 round)", self.name),
            Some(n) => write!(f, "{} ({} rounds)", self.name, n),
            None => write!(f, "{}", self.name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timed_and_indefinite() {
        assert_eq!(
            Condition::parse("Stunned:2").unwrap(),
            Condition::new("stunned", Some(2))
        );
        assert_eq!(
            Condition::parse("prone").unwrap(),
            Condition::new("prone", None)
        );
        assert_eq!(
            Condition::parse("blinded 3").unwrap(),
            Condition::new("blinded", Some(3))
        );
    }

    #[test]
    fn rejects_bad_durations() {
        assert_eq!(
            Condition::parse("stunned:0"),
            Err(ConditionError::ZeroDuration)
        );
        assert!(matches!(
            Condition::parse("stunned:x"),
            Err(ConditionError::InvalidDuration(_))
        ));
        assert_eq!(Condition::parse(":2"), Err(ConditionError::EmptyName));
    }

    #[test]
    fn two_round_condition_lasts_two_ticks() {
        let mut c = Condition::new("stunned", Some(2));
        assert!(!c.tick());
        assert!(!c.is_expired());
        assert!(c.tick());
        assert!(c.is_expired());
    }

    #[test]
    fn zero_duration_does_not_underflow() {
        let mut c = Condition::new("stunned", Some(0));
        assert!(c.tick());
        assert_eq!(c.rounds, Some(0));
    }

    #[test]
    fn indefinite_never_expires() {
        let mut c = Condition::new("prone", None);
        for _ in 0..10 {
            assert!(!c.tick());
        }
    }

    #[test]
    fn tick_all_removes_only_expired() {
        let mut list = vec![
            Condition::new("stunned", Some(1)),
            Condition::new("prone", None),
            Condition::new("poisoned", Some(3)),
        ];
        let expired = tick_all(&mut list);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].name, "stunned");
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].rounds, Some(2));
    }
}
