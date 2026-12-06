//! Timed conditions applied to combatants (e.g. "stunned for 2 rounds").
//!
//! A condition counts down once per round and is dropped automatically
//! by the encounter once it reaches zero.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A named status effect with a number of rounds remaining.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub name: String,
    pub remaining: u32,
}

impl Condition {
    /// Creates a new condition. The name is trimmed, lowercased and has its
    /// internal whitespace collapsed so that "  Stunned " and "stunned"
    /// are treated as the same condition.
    pub fn new(name: &str, rounds: u32) -> Self {
        Condition {
            name: normalize_name(name),
            remaining: rounds,
        }
    }

    /// Advances the condition by one round.
    ///
    /// Returns `true` if the condition has expired as a result.
    pub fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.is_expired()
    }

    /// Whether the condition no longer has any rounds left.
    pub fn is_expired(&self) -> bool {
        self.remaining == 0
    }

    /// Whether this condition matches the given name, ignoring case and
    /// surrounding whitespace.
    pub fn matches(&self, name: &str) -> bool {
        self.name == normalize_name(name)
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.remaining {
            0 => write!(f, "{} (expiring)", self.name),
            1 => write!(f, "{} (1 round left)", self.name),
            n => write!(f, "{} ({} rounds left)", self.name, n),
        }
    }
}

/// Errors produced when parsing a condition from user input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseConditionError {
    Empty,
    MissingName,
    MissingDuration,
    InvalidDuration(String),
    ZeroDuration,
}

impl fmt::Display for ParseConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseConditionError::Empty => write!(f, "condition cannot be empty"),
            ParseConditionError::MissingName => write!(f, "condition is missing a name"),
            ParseConditionError::MissingDuration => {
                write!(f, "condition is missing a duration (e.g. 'stunned for 2 rounds')")
            }
            ParseConditionError::InvalidDuration(s) => {
                write!(f, "'{}' is not a valid number of rounds", s)
            }
            ParseConditionError::ZeroDuration => {
                write!(f, "condition must last at least 1 round")
            }
        }
    }
}

impl Error for ParseConditionError {}

impl FromStr for Condition {
    type Err = ParseConditionError;

    /// Parses inputs such as:
    ///
    /// - `stunned for 2 rounds`
    /// - `prone for 1 round`
    /// - `frightened 3`
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut tokens: Vec<&str> = s.split_whitespace().collect();
        if tokens.is_empty() {
            return Err(ParseConditionError::Empty);
        }

        if let Some(last) = tokens.last() {
            let lower = last.to_ascii_lowercase();
            if matches!(lower.as_str(), "round" | "rounds" | "rnd" | "rnds") {
                tokens.pop();
            }
        }

        let duration_token = tokens.pop().ok_or(ParseConditionError::MissingDuration)?;
        let rounds: u32 = match duration_token.parse() {
            Ok(n) => n,
            Err(_) if tokens.is_empty() => return Err(ParseConditionError::MissingDuration),
            Err(_) => {
                return Err(ParseConditionError::InvalidDuration(duration_token.to_string()))
            }
        };
        if rounds == 0 {
            return Err(ParseConditionError::ZeroDuration);
        }

        if tokens.last().map(|t| t.eq_ignore_ascii_case("for")).unwrap_or(false) {
            tokens.pop();
        }

        if tokens.is_empty() {
            return Err(ParseConditionError::MissingName);
        }

        Ok(Condition::new(&tokens.join(" "), rounds))
    }
}

fn normalize_name(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_pluralizes_rounds() {
        assert_eq!(Condition::new("stunned", 2).to_string(), "stunned (2 rounds left)");
        assert_eq!(Condition::new("stunned", 1).to_string(), "stunned (1 round left)");
        assert_eq!(Condition::new("stunned", 0).to_string(), "stunned (expiring)");
    }

    #[test]
    fn names_are_normalized() {
        let c = Condition::new("  Hold   Person ", 3);
        assert_eq!(c.name, "hold person");
        assert!(c.matches("HOLD PERSON"));
    }

    #[test]
    fn tick_counts_down_and_expires() {
        let mut c = Condition::new("prone", 2);
        assert!(!c.tick());
        assert!(c.tick());
        assert!(c.is_expired());
        assert!(c.tick());
        assert_eq!(c.remaining, 0);
    }

    #[test]
    fn parses_common_forms() {
        assert_eq!("stunned for 2 rounds".parse(), Ok(Condition::new("stunned", 2)));
        assert_eq!("Prone for 1 round".parse(), Ok(Condition::new("prone", 1)));
        assert_eq!("frightened 3".parse(), Ok(Condition::new("frightened", 3)));
        assert_eq!(
            "hold person for 10 rounds".parse(),
            Ok(Condition::new("hold person", 10))
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!("".parse::<Condition>(), Err(ParseConditionError::Empty));
        assert_eq!("stunned".parse::<Condition>(), Err(ParseConditionError::MissingDuration));
        assert_eq!("for 2 rounds".parse::<Condition>(), Err(ParseConditionError::MissingName));
        assert_eq!("stunned 0".parse::<Condition>(), Err(ParseConditionError::ZeroDuration));
        assert_eq!(
            "stunned for two rounds".parse::<Condition>(),
            Err(ParseConditionError::InvalidDuration("two".to_string()))
        );
    }
}
