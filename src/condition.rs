//! Timed conditions such as "stunned for 2 rounds".
//!
//! A condition is attached to a combatant and counts down once at the end of
//! that combatant's turn. When the counter reaches zero the condition has
//! expired and should be removed by the encounter.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A named status effect with a remaining duration measured in rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    pub remaining: u32,
}

/// Errors produced while parsing a condition specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionError {
    Empty,
    MissingDuration(String),
    InvalidDuration(String),
    ZeroDuration,
}

impl fmt::Display for ConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConditionError::Empty => write!(f, "condition name cannot be empty"),
            ConditionError::MissingDuration(name) => {
                write!(f, "condition '{}' is missing a duration", name)
            }
            ConditionError::InvalidDuration(raw) => {
                write!(f, "'{}' is not a valid number of rounds", raw)
            }
            ConditionError::ZeroDuration => {
                write!(f, "condition duration must be at least 1 round")
            }
        }
    }
}

impl std::error::Error for ConditionError {}

impl Condition {
    /// Create a new condition lasting `rounds` rounds.
    pub fn new(name: impl Into<String>, rounds: u32) -> Self {
        Condition {
            name: name.into(),
            remaining: rounds,
        }
    }

    /// Parse specs like `stunned:2`, `stunned 2` or `stunned for 2 rounds`.
    pub fn parse(spec: &str) -> Result<Self, ConditionError> {
        let spec = spec.trim();
        if spec.is_empty() {
            return Err(ConditionError::Empty);
        }

        let (name, rest) = if let Some((name, rest)) = spec.split_once(':') {
            (name.trim(), rest.trim())
        } else {
            let mut parts = spec.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or("").trim();
            let rest = parts.next().unwrap_or("").trim();
            (name, rest)
        };

        if name.is_empty() {
            return Err(ConditionError::Empty);
        }

        let rest = rest.strip_prefix("for").map(str::trim).unwrap_or(rest);
        let number = rest
            .trim_end_matches("rounds")
            .trim_end_matches("round")
            .trim();

        if number.is_empty() {
            return Err(ConditionError::MissingDuration(name.to_string()));
        }

        let rounds: u32 = number
            .parse()
            .map_err(|_| ConditionError::InvalidDuration(number.to_string()))?;

        if rounds == 0 {
            return Err(ConditionError::ZeroDuration);
        }

        Ok(Condition::new(name.to_lowercase(), rounds))
    }

    /// Count down one round. Returns `true` if the condition has now expired.
    ///
    /// Previously this used a plain `-= 1`, which panicked in debug builds
    /// (and wrapped to `u32::MAX` in release) when a zero-duration condition
    /// was loaded from a hand-edited TOML file.
    pub fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.is_expired()
    }

    /// A condition is expired once no rounds remain.
    pub fn is_expired(&self) -> bool {
        self.remaining == 0
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = if self.remaining == 1 { "round" } else { "rounds" };
        write!(f, "{} ({} {})", self.name, self.remaining, unit)
    }
}

/// Tick every condition in the list and drop the expired ones.
/// Returns the names of conditions that expired this tick.
pub fn tick_all(conditions: &mut Vec<Condition>) -> Vec<String> {
    let mut expired = Vec::new();
    conditions.retain_mut(|c| {
        if c.tick() {
            expired.push(c.name.clone());
            false
        } else {
            true
        }
    });
    expired
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colon_form() {
        assert_eq!(Condition::parse("stunned:2").unwrap(), Condition::new("stunned", 2));
    }

    #[test]
    fn parses_natural_form() {
        assert_eq!(
            Condition::parse("Stunned for 2 rounds").unwrap(),
            Condition::new("stunned", 2)
        );
        assert_eq!(
            Condition::parse("prone for 1 round").unwrap(),
            Condition::new("prone", 1)
        );
    }

    #[test]
    fn rejects_zero_and_missing_duration() {
        assert_eq!(Condition::parse("stunned:0"), Err(ConditionError::ZeroDuration));
        assert!(matches!(
            Condition::parse("stunned"),
            Err(ConditionError::MissingDuration(_))
        ));
    }

    #[test]
    fn one_round_condition_expires_after_single_tick() {
        let mut c = Condition::new("stunned", 1);
        assert!(!c.is_expired());
        assert!(c.tick());
    }

    #[test]
    fn zero_duration_does_not_underflow() {
        let mut c = Condition::new("broken", 0);
        assert!(c.tick());
        assert_eq!(c.remaining, 0);
    }

    #[test]
    fn tick_all_removes_expired() {
        let mut list = vec![Condition::new("stunned", 1), Condition::new("blessed", 3)];
        let expired = tick_all(&mut list);
        assert_eq!(expired, vec!["stunned".to_string()]);
        assert_eq!(list, vec![Condition::new("blessed", 2)]);
    }
}
