//! Timed and indefinite conditions that can be attached to combatants.
//!
//! A condition such as "stunned for 2 rounds" counts down at the end of
//! the afflicted combatant's turn. When its remaining duration reaches
//! zero it expires and is removed from the combatant.

use std::fmt;
use std::str::FromStr;

/// How long a condition lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duration {
    /// Lasts for the given number of the combatant's turns (rounds).
    Rounds(u32),
    /// Lasts until removed manually.
    Indefinite,
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Duration::Rounds(1) => write!(f, "1 round"),
            Duration::Rounds(n) => write!(f, "{} rounds", n),
            Duration::Indefinite => write!(f, "indefinite"),
        }
    }
}

/// A named condition with a duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    name: String,
    duration: Duration,
}

impl Condition {
    /// Create a condition lasting a fixed number of rounds.
    pub fn timed(name: impl Into<String>, rounds: u32) -> Self {
        Condition {
            name: normalize_name(&name.into()),
            duration: Duration::Rounds(rounds),
        }
    }

    /// Create a condition that never expires on its own.
    pub fn indefinite(name: impl Into<String>) -> Self {
        Condition {
            name: normalize_name(&name.into()),
            duration: Duration::Indefinite,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// Returns true if the condition has run out.
    pub fn is_expired(&self) -> bool {
        matches!(self.duration, Duration::Rounds(0))
    }

    /// Count down one round. Returns true if the condition has now expired.
    pub fn tick(&mut self) -> bool {
        if let Duration::Rounds(n) = self.duration {
            self.duration = Duration::Rounds(n.saturating_sub(1));
        }
        self.is_expired()
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.duration {
            Duration::Indefinite => write!(f, "{}", self.name),
            Duration::Rounds(_) => write!(f, "{} ({} left)", self.name, self.duration),
        }
    }
}

/// Errors produced while parsing a condition description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseConditionError {
    Empty,
    InvalidRounds(String),
    ZeroRounds,
}

impl fmt::Display for ParseConditionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseConditionError::Empty => write!(f, "condition name cannot be empty"),
            ParseConditionError::InvalidRounds(s) => {
                write!(f, "'{}' is not a valid number of rounds", s)
            }
            ParseConditionError::ZeroRounds => {
                write!(f, "a timed condition must last at least 1 round")
            }
        }
    }
}

impl std::error::Error for ParseConditionError {}

impl FromStr for Condition {
    type Err = ParseConditionError;

    /// Accepts the following forms:
    ///
    /// - `stunned`                 (indefinite)
    /// - `stunned 2`               (2 rounds)
    /// - `stunned:2`               (2 rounds)
    /// - `stunned for 2 rounds`    (2 rounds)
    /// - `stunned for 1 round`     (1 round)
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.is_empty() {
            return Err(ParseConditionError::Empty);
        }

        if let Some((name, rounds)) = s.split_once(':') {
            return build_timed(name, rounds.trim());
        }

        let words: Vec<&str> = s.split_whitespace().collect();

        // "<name...> for <n> round(s)"
        if let Some(pos) = words.iter().rposition(|w| w.eq_ignore_ascii_case("for")) {
            let rest = &words[pos + 1..];
            let unit_ok = match rest.get(1) {
                None => true,
                Some(u) => u.eq_ignore_ascii_case("round") || u.eq_ignore_ascii_case("rounds"),
            };
            if pos > 0 && !rest.is_empty() && rest.len() <= 2 && unit_ok {
                return build_timed(&words[..pos].join(" "), rest[0]);
            }
        }

        // "<name...> <n>"
        if words.len() > 1 {
            let last = words[words.len() - 1];
            if last.chars().all(|c| c.is_ascii_digit()) {
                return build_timed(&words[..words.len() - 1].join(" "), last);
            }
        }

        Ok(Condition::indefinite(s))
    }
}

fn build_timed(name: &str, rounds: &str) -> Result<Condition, ParseConditionError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ParseConditionError::Empty);
    }
    let n: u32 = rounds
        .parse()
        .map_err(|_| ParseConditionError::InvalidRounds(rounds.to_string()))?;
    if n == 0 {
        return Err(ParseConditionError::ZeroRounds);
    }
    Ok(Condition::timed(name, n))
}

fn normalize_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_name_as_indefinite() {
        let c: Condition = "Prone".parse().unwrap();
        assert_eq!(c.name(), "prone");
        assert_eq!(c.duration(), Duration::Indefinite);
    }

    #[test]
    fn parses_various_timed_forms() {
        for input in ["stunned 2", "stunned:2", "stunned for 2 rounds", "Stunned for 2"] {
            let c: Condition = input.parse().unwrap();
            assert_eq!(c.name(), "stunned", "input: {}", input);
            assert_eq!(c.duration(), Duration::Rounds(2), "input: {}", input);
        }
    }

    #[test]
    fn multi_word_names_are_kept() {
        let c: Condition = "hunter's mark for 1 round".parse().unwrap();
        assert_eq!(c.name(), "hunter's mark");
        assert_eq!(c.duration(), Duration::Rounds(1));
    }

    #[test]
    fn rejects_zero_and_garbage_rounds() {
        assert_eq!("stunned:0".parse::<Condition>(), Err(ParseConditionError::ZeroRounds));
        assert!(matches!(
            "stunned:abc".parse::<Condition>(),
            Err(ParseConditionError::InvalidRounds(_))
        ));
        assert_eq!("   ".parse::<Condition>(), Err(ParseConditionError::Empty));
    }

    #[test]
    fn tick_counts_down_and_expires() {
        let mut c = Condition::timed("stunned", 2);
        assert!(!c.tick());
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
