//! Timed and indefinite conditions that can be attached to combatants.

use std::fmt;

/// How long a condition lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duration {
    /// Lasts for the given number of the affected combatant's turns.
    Rounds(u32),
    /// Lasts until removed manually.
    Indefinite,
}

/// A named condition such as "stunned" or "prone".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub name: String,
    pub duration: Duration,
}

impl Condition {
    /// Create a condition. `None` rounds means the condition is indefinite.
    pub fn new(name: impl Into<String>, rounds: Option<u32>) -> Self {
        let duration = match rounds {
            Some(n) => Duration::Rounds(n),
            None => Duration::Indefinite,
        };
        Condition { name: name.into(), duration }
    }

    /// Parse a condition spec like `stunned` or `stunned:2`.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let spec = spec.trim();
        let (name, rounds) = match spec.split_once(':') {
            Some((name, rounds)) => {
                let rounds: u32 = rounds
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid round count in '{}'", spec))?;
                if rounds == 0 {
                    return Err(format!("condition '{}' must last at least 1 round", name));
                }
                (name.trim(), Some(rounds))
            }
            None => (spec, None),
        };
        if name.is_empty() {
            return Err("condition name cannot be empty".to_string());
        }
        Ok(Condition::new(name, rounds))
    }

    /// Count down one round. Returns `true` if the condition has now expired.
    pub fn tick(&mut self) -> bool {
        match &mut self.duration {
            Duration::Rounds(n) => {
                *n = n.saturating_sub(1);
                *n == 0
            }
            Duration::Indefinite => false,
        }
    }

    /// Whether the condition has run out.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timed_condition() {
        let c = Condition::parse("stunned:2").unwrap();
        assert_eq!(c.name, "stunned");
        assert_eq!(c.duration, Duration::Rounds(2));
    }

    #[test]
    fn parses_indefinite_condition() {
        let c = Condition::parse("prone").unwrap();
        assert_eq!(c.duration, Duration::Indefinite);
    }

    #[test]
    fn rejects_bad_specs() {
        assert!(Condition::parse("stunned:x").is_err());
        assert!(Condition::parse("stunned:0").is_err());
        assert!(Condition::parse(":2").is_err());
    }

    #[test]
    fn tick_expires_after_duration() {
        let mut c = Condition::new("stunned", Some(2));
        assert!(!c.tick());
        assert!(c.tick());
        assert!(c.is_expired());
    }

    #[test]
    fn indefinite_never_expires() {
        let mut c = Condition::new("prone", None);
        for _ in 0..10 {
            assert!(!c.tick());
        }
    }
}
