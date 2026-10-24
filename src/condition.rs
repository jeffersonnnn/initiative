use std::fmt;

/// How long a condition lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duration {
    /// Lasts the given number of the affected combatant's turns.
    Rounds(u32),
    /// Lasts until removed manually.
    Indefinite,
}

/// A status effect such as "stunned" or "blessed" applied to a combatant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    pub name: String,
    pub duration: Duration,
}

impl Condition {
    pub fn new(name: impl Into<String>, duration: Duration) -> Self {
        Condition { name: name.into(), duration }
    }

    pub fn timed(name: impl Into<String>, rounds: u32) -> Self {
        Condition::new(name, Duration::Rounds(rounds))
    }

    pub fn indefinite(name: impl Into<String>) -> Self {
        Condition::new(name, Duration::Indefinite)
    }

    /// Advances the condition by one turn of the affected combatant.
    ///
    /// Returns `true` if the condition has now expired and should be removed.
    pub fn tick(&mut self) -> bool {
        match &mut self.duration {
            Duration::Rounds(n) => {
                *n = n.saturating_sub(1);
                *n == 0
            }
            Duration::Indefinite => false,
        }
    }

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
    fn timed_condition_expires_after_its_rounds() {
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
    fn display_formats_remaining_rounds() {
        assert_eq!(Condition::timed("stunned", 1).to_string(), "stunned (1 round)");
        assert_eq!(Condition::timed("blessed", 3).to_string(), "blessed (3 rounds)");
        assert_eq!(Condition::indefinite("prone").to_string(), "prone");
    }
}
