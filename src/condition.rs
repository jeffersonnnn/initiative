//! Timed and indefinite conditions that can be attached to combatants.
//!
//! A condition such as "stunned for 2 rounds" counts down each time the
//! affected combatant's turn ends. When the remaining duration reaches zero,
//! the condition expires and should be removed by the caller.

use std::fmt;
use std::str::FromStr;

/// How long a condition lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duration {
    /// Lasts a fixed number of rounds.
    Rounds(u32),
    /// Lasts until it is removed manually.
    Indefinite,
}

/// A named status effect applied to a combatant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub name: String,
    pub duration: Duration,
}

impl Condition {
    /// Creates a condition lasting a fixed number of rounds.
    pub fn timed(name: impl Into<String>, rounds: u32) -> Self {
        Self {
            name: name.into(),
            duration: Duration::Rounds(rounds),
        }
    }

    /// Creates a condition with no automatic expiry.
    pub fn indefinite(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            duration: Duration::Indefinite,
        }
    }

    /// Advances the condition by one round.
    ///
    /// Returns `true` if the condition has expired and should be removed.
    pub fn tick(&mut self) -> bool {
        match &mut self.duration {
            Duration::Rounds(remaining) => {
                *remaining = remaining.saturating_sub(1);
                *remaining == 0
            }
            Duration::Indefinite => false,
        }
    }

    /// Returns `true` if the condition has no rounds remaining.
    pub fn is_expired(&self) -> bool {
        matches!(self.duration, Duration::Rounds(0))
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.duration {
            Duration::Rounds(1) => write!(f, "{} (1 round)", self.name),
            Duration::Rounds(n) => write!(f, "{} ({} rounds)", self.name, n),
            Duration::Indefinite => write!(f, "{}", self.name),
        }
    }
}

/// Errors that can occur while parsing a condition from text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseConditionError {
    EmptyName,
    InvalidDuration(String),
}

impl fmt::Display for ParseConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "condition name cannot be empty"),
            Self::InvalidDuration(s) => write!(f, "invalid duration '{}'", s),
        }
    }
}

impl std::error::Error for ParseConditionError {}

impl FromStr for Condition {
    type Err = ParseConditionError;

    /// Parses `name` or `name:rounds`, e.g. `stunned:2` or `prone`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (name, rounds) = match s.split_once(':') {
            Some((name, rounds)) => (name.trim(), Some(rounds.trim())),
            None => (s.trim(), None),
        };

        if name.is_empty() {
            return Err(ParseConditionError::EmptyName);
        }

        match rounds {
            None => Ok(Self::indefinite(name)),
            Some(r) => match r.parse::<u32>() {
                Ok(n) if n > 0 => Ok(Self::timed(name, n)),
                _ => Err(ParseConditionError::InvalidDuration(r.to_string())),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_condition_expires_after_rounds() {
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
    fn parses_timed_and_indefinite() {
        assert_eq!("stunned:2".parse(), Ok(Condition::timed("stunned", 2)));
        assert_eq!("prone".parse(), Ok(Condition::indefinite("prone")));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(
            ":3".parse::<Condition>(),
            Err(ParseConditionError::EmptyName)
        );
        assert!(matches!(
            "stunned:0".parse::<Condition>(),
            Err(ParseConditionError::InvalidDuration(_))
        ));
        assert!(matches!(
            "stunned:abc".parse::<Condition>(),
            Err(ParseConditionError::InvalidDuration(_))
        ));
    }

    #[test]
    fn display_formats_duration() {
        assert_eq!(Condition::timed("stunned", 1).to_string(), "stunned (1 round)");
        assert_eq!(Condition::timed("stunned", 3).to_string(), "stunned (3 rounds)");
        assert_eq!(Condition::indefinite("prone").to_string(), "prone");
    }
}
