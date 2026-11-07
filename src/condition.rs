use std::error::Error;
use std::fmt;

/// A status effect attached to a combatant, optionally limited to a number
/// of rounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub name: String,
    /// Rounds left before the condition expires. `None` means it lasts
    /// until removed by hand.
    pub remaining: Option<u32>,
}

impl Condition {
    pub fn indefinite(name: impl Into<String>) -> Self {
        Self { name: name.into(), remaining: None }
    }

    pub fn timed(name: impl Into<String>, rounds: u32) -> Self {
        Self { name: name.into(), remaining: Some(rounds) }
    }

    pub fn is_timed(&self) -> bool {
        self.remaining.is_some()
    }

    pub fn is_expired(&self) -> bool {
        self.remaining == Some(0)
    }

    /// Count down one round. Returns `true` if the condition has now expired.
    /// Indefinite conditions never expire.
    pub fn tick(&mut self) -> bool {
        match self.remaining.as_mut() {
            Some(left) => {
                *left = left.saturating_sub(1);
                *left == 0
            }
            None => false,
        }
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.remaining {
            Some(1) => write!(f, "{} (1 round left)", self.name),
            Some(n) => write!(f, "{} ({} rounds left)", self.name, n),
            None => write!(f, "{}", self.name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionError {
    Empty,
    BadDuration(String),
    ZeroDuration,
}

impl fmt::Display for ConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConditionError::Empty => write!(f, "condition name cannot be empty"),
            ConditionError::BadDuration(s) => {
                write!(f, "could not understand duration '{}' (try '2 rounds')", s)
            }
            ConditionError::ZeroDuration => write!(f, "duration must be at least 1 round"),
        }
    }
}

impl Error for ConditionError {}

/// Parse phrases like `stunned`, `stunned for 2 rounds` or `prone for 1`.
pub fn parse(input: &str) -> Result<Condition, ConditionError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(ConditionError::Empty);
    }

    let Some((name, duration)) = input.rsplit_once(" for ") else {
        return Ok(Condition::indefinite(input));
    };

    let name = name.trim();
    if name.is_empty() {
        return Err(ConditionError::Empty);
    }

    let rounds = parse_duration(duration.trim())?;
    Ok(Condition::timed(name, rounds))
}

fn parse_duration(text: &str) -> Result<u32, ConditionError> {
    let mut parts = text.split_whitespace();
    let bad = || ConditionError::BadDuration(text.to_string());

    let number: u32 = parts.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;

    match parts.next().map(|u| u.to_ascii_lowercase()) {
        None => {}
        Some(unit) if matches!(unit.as_str(), "round" | "rounds" | "rnd" | "rnds" | "r") => {}
        Some(_) => return Err(bad()),
    }

    if parts.next().is_some() {
        return Err(bad());
    }
    if number == 0 {
        return Err(ConditionError::ZeroDuration);
    }
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_indefinite() {
        assert_eq!(parse("prone").unwrap(), Condition::indefinite("prone"));
    }

    #[test]
    fn parses_timed() {
        assert_eq!(parse("stunned for 2 rounds").unwrap(), Condition::timed("stunned", 2));
        assert_eq!(parse("blessed for 1 round").unwrap(), Condition::timed("blessed", 1));
        assert_eq!(parse("held for 3").unwrap(), Condition::timed("held", 3));
    }

    #[test]
    fn rejects_bad_durations() {
        assert_eq!(parse("stunned for 0 rounds"), Err(ConditionError::ZeroDuration));
        assert!(matches!(parse("stunned for ever"), Err(ConditionError::BadDuration(_))));
        assert!(matches!(parse("stunned for 2 minutes"), Err(ConditionError::BadDuration(_))));
        assert_eq!(parse("   "), Err(ConditionError::Empty));
    }

    #[test]
    fn tick_counts_down_and_expires() {
        let mut c = Condition::timed("stunned", 2);
        assert!(!c.tick());
        assert_eq!(c.to_string(), "stunned (1 round left)");
        assert!(c.tick());
        assert!(c.is_expired());
    }

    #[test]
    fn indefinite_never_expires() {
        let mut c = Condition::indefinite("prone");
        for _ in 0..10 {
            assert!(!c.tick());
        }
    }
}
