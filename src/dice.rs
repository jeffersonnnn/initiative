//! Dice expression parsing and rolling.
//!
//! Supports expressions such as `d20`, `d20+3`, `2d6-1`, `1d8 + 2`, and plain
//! integers like `15` (useful for manually entered initiative).
//!
//! Parsing is separated from rolling so that expressions can be validated up
//! front and rolled later with any random number generator, which keeps the
//! rolling logic testable.

use std::fmt;
use std::str::FromStr;

use rand::Rng;

/// Upper bound on the number of dice in a single expression.
const MAX_DICE: u32 = 100;
/// Upper bound on the number of sides on a single die.
const MAX_SIDES: u32 = 1000;

/// Errors that can occur while parsing a dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    InvalidCount(String),
    InvalidSides(String),
    InvalidModifier(String),
    ZeroSides,
    ZeroDice,
    TooManyDice(u32),
    TooManySides(u32),
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "dice expression is empty"),
            DiceError::InvalidCount(s) => write!(f, "invalid dice count '{}'", s),
            DiceError::InvalidSides(s) => write!(f, "invalid number of sides '{}'", s),
            DiceError::InvalidModifier(s) => write!(f, "invalid modifier '{}'", s),
            DiceError::ZeroSides => write!(f, "a die must have at least one side"),
            DiceError::ZeroDice => write!(f, "must roll at least one die"),
            DiceError::TooManyDice(n) => {
                write!(f, "too many dice ({}), maximum is {}", n, MAX_DICE)
            }
            DiceError::TooManySides(n) => {
                write!(f, "too many sides ({}), maximum is {}", n, MAX_SIDES)
            }
        }
    }
}

impl std::error::Error for DiceError {}

/// A parsed dice expression: `count`d`sides` plus a flat `modifier`.
///
/// A plain number is represented with `count == 0` and the value stored in
/// `modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

/// The outcome of rolling a [`DiceExpr`], including individual die results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollResult {
    pub rolls: Vec<u32>,
    pub modifier: i32,
    pub total: i32,
}

impl DiceExpr {
    /// A constant value with no dice involved.
    pub fn flat(value: i32) -> Self {
        DiceExpr { count: 0, sides: 0, modifier: value }
    }

    /// Returns true if this expression involves no randomness.
    pub fn is_flat(&self) -> bool {
        self.count == 0
    }

    /// Roll the expression using the supplied random number generator.
    pub fn roll_with<R: Rng + ?Sized>(&self, rng: &mut R) -> RollResult {
        let rolls: Vec<u32> = (0..self.count).map(|_| rng.gen_range(1..=self.sides)).collect();
        let sum: i32 = rolls.iter().map(|&r| r as i32).sum();
        RollResult { total: sum + self.modifier, rolls, modifier: self.modifier }
    }

    /// Roll the expression using the thread-local RNG.
    pub fn roll(&self) -> RollResult {
        self.roll_with(&mut rand::thread_rng())
    }

    /// Smallest possible total.
    pub fn min(&self) -> i32 {
        self.count as i32 + self.modifier
    }

    /// Largest possible total.
    pub fn max(&self) -> i32 {
        (self.count * self.sides) as i32 + self.modifier
    }
}

impl FromStr for DiceExpr {
    type Err = DiceError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
        let cleaned = cleaned.to_ascii_lowercase();
        if cleaned.is_empty() {
            return Err(DiceError::Empty);
        }

        let Some(d_pos) = cleaned.find('d') else {
            // No dice: treat the whole thing as a flat integer.
            let value = cleaned
                .parse::<i32>()
                .map_err(|_| DiceError::InvalidModifier(cleaned.clone()))?;
            return Ok(DiceExpr::flat(value));
        };

        let (count_str, rest) = cleaned.split_at(d_pos);
        let rest = &rest[1..];

        let count = if count_str.is_empty() {
            1
        } else {
            count_str
                .parse::<u32>()
                .map_err(|_| DiceError::InvalidCount(count_str.to_string()))?
        };

        let mod_pos = rest.find(|c| c == '+' || c == '-');
        let (sides_str, mod_str) = match mod_pos {
            Some(pos) => rest.split_at(pos),
            None => (rest, ""),
        };

        let sides = sides_str
            .parse::<u32>()
            .map_err(|_| DiceError::InvalidSides(sides_str.to_string()))?;

        let modifier = parse_modifier(mod_str)?;

        if count == 0 {
            return Err(DiceError::ZeroDice);
        }
        if count > MAX_DICE {
            return Err(DiceError::TooManyDice(count));
        }
        if sides == 0 {
            return Err(DiceError::ZeroSides);
        }
        if sides > MAX_SIDES {
            return Err(DiceError::TooManySides(sides));
        }

        Ok(DiceExpr { count, sides, modifier })
    }
}

/// Parse a chain of signed modifiers such as `+3`, `-1`, or `+2-1`.
fn parse_modifier(s: &str) -> Result<i32, DiceError> {
    if s.is_empty() {
        return Ok(0);
    }

    let mut total = 0i32;
    let mut chars = s.char_indices().peekable();
    while let Some((start, sign)) = chars.next() {
        if sign != '+' && sign != '-' {
            return Err(DiceError::InvalidModifier(s.to_string()));
        }
        let mut end = s.len();
        while let Some(&(idx, c)) = chars.peek() {
            if c == '+' || c == '-' {
                end = idx;
                break;
            }
            chars.next();
        }
        let digits = &s[start + 1..end];
        let value = digits
            .parse::<i32>()
            .map_err(|_| DiceError::InvalidModifier(s.to_string()))?;
        total = if sign == '+' { total + value } else { total - value };
    }
    Ok(total)
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_flat() {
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

impl fmt::Display for RollResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.rolls.is_empty() {
            return write!(f, "{}", self.total);
        }
        let parts: Vec<String> = self.rolls.iter().map(|r| r.to_string()).collect();
        write!(f, "[{}]", parts.join(", "))?;
        match self.modifier {
            0 => {}
            m if m > 0 => write!(f, " + {}", m)?,
            m => write!(f, " - {}", -m)?,
        }
        write!(f, " = {}", self.total)
    }
}

/// Convenience helper: parse and roll an expression in one step, returning
/// only the total.
pub fn roll(expr: &str) -> Result<i32, DiceError> {
    Ok(expr.parse::<DiceExpr>()?.roll().total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_die() {
        let e: DiceExpr = "d20".parse().unwrap();
        assert_eq!(e, DiceExpr { count: 1, sides: 20, modifier: 0 });
    }

    #[test]
    fn parses_die_with_modifier() {
        let e: DiceExpr = "d20+3".parse().unwrap();
        assert_eq!(e, DiceExpr { count: 1, sides: 20, modifier: 3 });
        let e: DiceExpr = "2d6 - 1".parse().unwrap();
        assert_eq!(e, DiceExpr { count: 2, sides: 6, modifier: -1 });
    }

    #[test]
    fn parses_chained_modifiers() {
        let e: DiceExpr = "1d8+2-1".parse().unwrap();
        assert_eq!(e.modifier, 1);
    }

    #[test]
    fn parses_flat_values() {
        let e: DiceExpr = "15".parse().unwrap();
        assert!(e.is_flat());
        assert_eq!(e.roll().total, 15);
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!("".parse::<DiceExpr>(), Err(DiceError::Empty));
        assert_eq!("d0".parse::<DiceExpr>(), Err(DiceError::ZeroSides));
        assert_eq!("0d6".parse::<DiceExpr>(), Err(DiceError::ZeroDice));
        assert!("dx".parse::<DiceExpr>().is_err());
        assert!("d20+".parse::<DiceExpr>().is_err());
        assert!("abc".parse::<DiceExpr>().is_err());
    }

    #[test]
    fn rolls_stay_in_bounds() {
        let e: DiceExpr = "3d6+2".parse().unwrap();
        for _ in 0..500 {
            let r = e.roll();
            assert_eq!(r.rolls.len(), 3);
            assert!(r.total >= e.min() && r.total <= e.max());
        }
    }

    #[test]
    fn display_round_trips() {
        for s in ["d20", "d20+3", "2d6-1", "12"] {
            let e: DiceExpr = s.parse().unwrap();
            assert_eq!(e.to_string(), s);
        }
    }
}
