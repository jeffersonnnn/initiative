//! Dice expression parsing and rolling.
//!
//! Supports expressions of the form `[N]dS[+/-M]`, for example `d20`,
//! `d20+3`, `2d6-1` or `D20 + 2`. A plain integer such as `15` is also
//! accepted and treated as a fixed value.

use std::fmt;

use rand::Rng;

/// Upper bound on dice count to keep rolls sane and avoid overflow.
const MAX_DICE: u32 = 100;
/// Upper bound on die size.
const MAX_SIDES: u32 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    InvalidCount(String),
    InvalidSides(String),
    InvalidModifier(String),
    OutOfRange(String),
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "empty dice expression"),
            DiceError::InvalidCount(s) => write!(f, "invalid dice count '{}'", s),
            DiceError::InvalidSides(s) => write!(f, "invalid die size '{}'", s),
            DiceError::InvalidModifier(s) => write!(f, "invalid modifier '{}'", s),
            DiceError::OutOfRange(s) => write!(f, "dice expression out of range: {}", s),
        }
    }
}

impl std::error::Error for DiceError {}

/// A parsed dice expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

impl DiceExpr {
    /// Parse an expression like `d20+3`, `2d6-1` or a plain number.
    pub fn parse(input: &str) -> Result<Self, DiceError> {
        // Strip all whitespace so "d20 + 3" works, and normalise case so
        // "D20" is accepted as well.
        let expr: String = input
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();

        if expr.is_empty() {
            return Err(DiceError::Empty);
        }

        // Plain number: fixed initiative value.
        if !expr.contains('d') {
            let value: i32 = expr
                .parse()
                .map_err(|_| DiceError::InvalidModifier(expr.clone()))?;
            return Ok(DiceExpr { count: 0, sides: 0, modifier: value });
        }

        let (count_str, rest) = expr.split_once('d').expect("checked contains 'd'");

        let count = if count_str.is_empty() {
            1
        } else {
            count_str
                .parse::<u32>()
                .map_err(|_| DiceError::InvalidCount(count_str.to_string()))?
        };

        // Previously only '+' was recognised, so "d20-1" failed to parse the
        // die size. Find the first sign after the die size instead.
        let (sides_str, modifier) = match rest.find(|c| c == '+' || c == '-') {
            Some(idx) => {
                let (sides, modifier_str) = rest.split_at(idx);
                let modifier = modifier_str
                    .parse::<i32>()
                    .map_err(|_| DiceError::InvalidModifier(modifier_str.to_string()))?;
                (sides, modifier)
            }
            None => (rest, 0),
        };

        let sides = sides_str
            .parse::<u32>()
            .map_err(|_| DiceError::InvalidSides(sides_str.to_string()))?;

        // A zero-sided die used to reach gen_range(1..=0) and panic.
        if sides == 0 || sides > MAX_SIDES {
            return Err(DiceError::OutOfRange(format!("d{}", sides)));
        }
        if count == 0 || count > MAX_DICE {
            return Err(DiceError::OutOfRange(format!("{} dice", count)));
        }

        Ok(DiceExpr { count, sides, modifier })
    }

    /// Roll the expression using the supplied random number generator.
    pub fn roll_with<R: Rng + ?Sized>(&self, rng: &mut R) -> i32 {
        let mut total: i32 = 0;
        for _ in 0..self.count {
            total += rng.gen_range(1..=self.sides) as i32;
        }
        total + self.modifier
    }

    /// Roll the expression using the thread-local RNG.
    pub fn roll(&self) -> i32 {
        self.roll_with(&mut rand::thread_rng())
    }

    /// Smallest possible result.
    pub fn min(&self) -> i32 {
        self.count as i32 + self.modifier
    }

    /// Largest possible result.
    pub fn max(&self) -> i32 {
        (self.count * self.sides) as i32 + self.modifier
    }
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.count == 0 {
            return write!(f, "{}", self.modifier);
        }
        if self.count == 1 {
            write!(f, "d{}", self.sides)?;
        } else {
            write!(f, "{}d{}", self.count, self.sides)?;
        }
        match self.modifier {
            0 => Ok(()),
            m if m > 0 => write!(f, "+{}", m),
            m => write!(f, "{}", m),
        }
    }
}

/// Convenience: parse and roll an expression in one step.
pub fn roll(input: &str) -> Result<i32, DiceError> {
    Ok(DiceExpr::parse(input)?.roll())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_die() {
        assert_eq!(
            DiceExpr::parse("d20").unwrap(),
            DiceExpr { count: 1, sides: 20, modifier: 0 }
        );
    }

    #[test]
    fn parses_positive_modifier() {
        assert_eq!(DiceExpr::parse("d20+3").unwrap().modifier, 3);
    }

    #[test]
    fn parses_negative_modifier() {
        let expr = DiceExpr::parse("d20-2").unwrap();
        assert_eq!(expr.sides, 20);
        assert_eq!(expr.modifier, -2);
    }

    #[test]
    fn accepts_uppercase_and_whitespace() {
        let expr = DiceExpr::parse(" 2D6 + 1 ").unwrap();
        assert_eq!(expr, DiceExpr { count: 2, sides: 6, modifier: 1 });
    }

    #[test]
    fn parses_fixed_value() {
        let expr = DiceExpr::parse("15").unwrap();
        assert_eq!(expr.count, 0);
        assert_eq!(expr.roll(), 15);
    }

    #[test]
    fn rejects_zero_sided_die() {
        assert!(matches!(DiceExpr::parse("d0"), Err(DiceError::OutOfRange(_))));
    }

    #[test]
    fn rejects_garbage() {
        assert!(DiceExpr::parse("").is_err());
        assert!(DiceExpr::parse("dx").is_err());
        assert!(DiceExpr::parse("d20+").is_err());
    }

    #[test]
    fn rolls_stay_in_range() {
        let expr = DiceExpr::parse("2d6-1").unwrap();
        for _ in 0..200 {
            let r = expr.roll();
            assert!(r >= expr.min() && r <= expr.max());
        }
    }

    #[test]
    fn display_round_trips() {
        for s in ["d20", "d20+3", "2d6-1", "7"] {
            assert_eq!(DiceExpr::parse(s).unwrap().to_string(), s);
        }
    }
}
