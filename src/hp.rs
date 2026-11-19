//! Hit point tracking for combatants.
//!
//! Hit points are optional: plenty of tables only want a turn-order
//! tracker, so a combatant without HP simply never shows a health bar.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitPoints {
    pub current: i32,
    pub max: i32,
}

impl HitPoints {
    /// Create a fresh pool at full health.
    pub fn new(max: i32) -> Self {
        let max = max.max(1);
        HitPoints { current: max, max }
    }

    /// Apply damage, never dropping below zero.
    pub fn damage(&mut self, amount: u32) {
        let amount = i32::try_from(amount).unwrap_or(i32::MAX);
        self.current = self.current.saturating_sub(amount).max(0);
    }

    /// Restore hit points, never exceeding the maximum.
    pub fn heal(&mut self, amount: u32) {
        let amount = i32::try_from(amount).unwrap_or(i32::MAX);
        self.current = self.current.saturating_add(amount).min(self.max);
    }

    /// A combatant at zero hit points is down.
    pub fn is_down(&self) -> bool {
        self.current <= 0
    }
}

impl fmt::Display for HitPoints {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HP {}/{}", self.current, self.max)?;
        if self.is_down() {
            write!(f, " [down]")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_full_health() {
        let hp = HitPoints::new(20);
        assert_eq!(hp.current, 20);
        assert_eq!(hp.max, 20);
    }

    #[test]
    fn max_is_at_least_one() {
        assert_eq!(HitPoints::new(0).max, 1);
        assert_eq!(HitPoints::new(-5).max, 1);
    }

    #[test]
    fn damage_clamps_at_zero() {
        let mut hp = HitPoints::new(10);
        hp.damage(4);
        assert_eq!(hp.current, 6);
        hp.damage(100);
        assert_eq!(hp.current, 0);
        assert!(hp.is_down());
    }

    #[test]
    fn heal_clamps_at_max() {
        let mut hp = HitPoints::new(10);
        hp.damage(7);
        hp.heal(3);
        assert_eq!(hp.current, 6);
        hp.heal(50);
        assert_eq!(hp.current, 10);
    }

    #[test]
    fn display_marks_down_combatants() {
        let mut hp = HitPoints::new(8);
        assert_eq!(hp.to_string(), "HP 8/8");
        hp.damage(8);
        assert_eq!(hp.to_string(), "HP 0/8 [down]");
    }
}
