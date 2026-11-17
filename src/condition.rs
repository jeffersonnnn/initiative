//! Timed and indefinite conditions applied to combatants.
//!
//! A condition either lasts a fixed number of rounds (e.g. `stunned:2`)
//! or stays until it is removed by hand (e.g. `prone`). Timed conditions
//! count down whenever their owner's turn ends and expire at zero.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    /// Remaining rounds. `None` means the condition lasts until removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u32>,
}

impl Condition {
    /// Creates a condition that lasts for a fixed number of rounds.
    pub fn timed(name: impl Into<String>, rounds: u32) -> Self {
        Self {
            name: normalize_name(&name.into()),
            rounds: Some(rounds),
        }
    }

    /// Creates a condition that lasts until explicitly removed.
    pub fn indefinite(name: impl Into<String>) -> Self {
        Self {
            name: normalize_name(&name.into()),
            rounds: None,
        }
    }

    pub fn is_indefinite(&self) -> bool {
        self.rounds.is_none()
    }

    pub fn is_expired(&self) -> bool {
        matches!(self.rounds, Some(0))
    }

    /// Counts the condition down by one round.
    ///
    /// Returns `true` if the condition expired as a result of this tick.
    /// Indefinite conditions never expire.
    pub fn tick(&mut self) -> bool {
        match self.rounds.as_mut() {
            Some(r) if *r > 0 => {
                *r -= 1;
                *r == 0
            }
            Some(_) => true,
            None => false,
        }
    }

    /// Returns true if this condition has the given name (case-insensitive).
    pub fn matches(&self, name: &str) -> bool {
        self.name == normalize_name(name)
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseConditionError {
    EmptyName,
    InvalidDuration(String),
    ZeroDuration,
}

impl fmt::Display for ParseConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "condition name cannot be empty"),
            Self::InvalidDuration(s) => write!(f, "invalid duration '{}': expected a number of rounds", s),
            Self::ZeroDuration => write!(f, "duration must be at least 1 round"),
        }
    }
}

impl std::error::Error for ParseConditionError {}

impl FromStr for Condition {
    type Err = ParseConditionError;

    /// Accepts `name`, `name:N`, or `name for N rounds`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();

        let (name, duration) = if let Some((name, dur)) = s.split_once(':') {
            (name, Some(dur.trim()))
        } else if let Some(idx) = s.to_ascii_lowercase().rfind(" for ") {
            let dur = s[idx + 5..].trim();
            let dur = dur
                .trim_end_matches("rounds")
                .trim_end_matches("round")
                .trim();
            (&s[..idx], Some(dur))
        } else {
            (s, None)
        };

        let name = name.trim();
        if name.is_empty() {
            return Err(ParseConditionError::EmptyName);
        }

        match duration {
            None => Ok(Condition::indefinite(name)),
            Some(d) => {
                let rounds: u32 = d
                    .parse()
                    .map_err(|_| ParseConditionError::InvalidDuration(d.to_string()))?;
                if rounds == 0 {
                    return Err(ParseConditionError::ZeroDuration);
                }
                Ok(Condition::timed(name, rounds))
            }
        }
    }
}

/// Ticks every condition in the list and removes the ones that expired.
///
/// Returns the expired conditions so callers can report them.
pub fn tick_all(conditions: &mut Vec<Condition>) -> Vec<Condition> {
    let mut expired = Vec::new();
    conditions.retain_mut(|c| {
        if c.tick() {
            expired.push(c.clone());
            false
        } else {
            true
        }
    });
    expired
}

fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bare_name_as_indefinite() {
        let c: Condition = "Prone".parse().unwrap();
        assert_eq!(c, Condition::indefinite("prone"));
        assert!(c.is_indefinite());
    }

    #[test]
    fn parses_colon_duration() {
        let c: Condition = "stunned:2".parse().unwrap();
        assert_eq!(c, Condition::timed("stunned", 2));
    }

    #[test]
    fn parses_natural_duration() {
        let c: Condition = "Stunned for 3 rounds".parse().unwrap();
        assert_eq!(c, Condition::timed("stunned", 3));
        let c: Condition = "blinded for 1 round".parse().unwrap();
        assert_eq!(c, Condition::timed("blinded", 1));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!("".parse::<Condition>(), Err(ParseConditionError::EmptyName));
        assert_eq!(":2".parse::<Condition>(), Err(ParseConditionError::EmptyName));
        assert_eq!("stunned:0".parse::<Condition>(), Err(ParseConditionError::ZeroDuration));
        assert!(matches!(
            "stunned:abc".parse::<Condition>(),
            Err(ParseConditionError::InvalidDuration(_))
        ));
    }

    #[test]
    fn timed_condition_expires() {
        let mut c = Condition::timed("stunned", 2);
        assert!(!c.tick());
        assert!(c.tick());
        assert!(c.is_expired());
    }

    #[test]
    fn indefinite_condition_never_expires() {
        let mut c = Condition::indefinite("prone");
        for _ in 0..10 {
            assert!(!c.tick());
        }
        assert!(!c.is_expired());
    }

    #[test]
    fn tick_all_removes_expired() {
        let mut list = vec![
            Condition::timed("stunned", 1),
            Condition::timed("poisoned", 3),
            Condition::indefinite("prone"),
        ];
        let expired = tick_all(&mut list);
        assert_eq!(expired, vec![Condition::timed("stunned", 0)]);
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|c| c.matches("POISONED")));
    }

    #[test]
    fn display_formats_duration() {
        assert_eq!(Condition::timed("stunned", 1).to_string(), "stunned (1 round)");
        assert_eq!(Condition::timed("stunned", 2).to_string(), "stunned (2 rounds)");
        assert_eq!(Condition::indefinite("prone").to_string(), "prone");
    }
}
