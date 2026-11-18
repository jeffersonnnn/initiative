//! Dice expression parsing and rolling.
//!
//! Supports expressions like `d20`, `d20+3`, `2d6-1`, and plain integers
//! (for manually entered initiative values). Rolling is delegated to a
//! [`Roller`] so the randomness source can be swapped out in tests.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

/// Upper bound on the number of dice in a single expression.
const MAX_DICE: u32 = 100;
/// Upper bound on the number of sides per die.
const MAX_SIDES: u32 = 1000;

/// Errors produced while parsing a dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    Malformed(String),
    InvalidCount(String),
    InvalidSides(String),
    InvalidModifier(String),
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "empty dice expression"),
            DiceError::Malformed(s) => {
                write!(f, "'{}' is not a dice expression (expected e.g. d20+3)", s)
            }
            DiceError::InvalidCount(s) => {
                write!(f, "invalid dice count '{}' (must be 1-{})", s, MAX_DICE)
            }
            DiceError::InvalidSides(s) => {
                write!(f, "invalid die size '{}' (must be 2-{})", s, MAX_SIDES)
            }
            DiceError::InvalidModifier(s) => write!(f, "invalid modifier '{}'", s),
        }
    }
}

impl std::error::Error for DiceError {}

/// A parsed dice expression of the form `NdS+M`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

impl DiceExpr {
    /// Roll this expression using the given roller.
    pub fn roll_with<R: Roller + ?Sized>(&self, roller: &mut R) -> RollResult {
        let rolls: Vec<u32> = (0..self.count).map(|_| roller.roll_die(self.sides)).collect();
        let sum: i32 = rolls.iter().map(|&r| r as i32).sum();
        RollResult {
            rolls,
            modifier: self.modifier,
            total: sum + self.modifier,
        }
    }

    /// Roll this expression using the default random roller.
    pub fn roll(&self) -> RollResult {
        self.roll_with(&mut XorShiftRoller::from_time())
    }
}

impl FromStr for DiceExpr {
    type Err = DiceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let cleaned: String = s
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if cleaned.is_empty() {
            return Err(DiceError::Empty);
        }

        let (count_part, rest) = cleaned
            .split_once('d')
            .ok_or_else(|| DiceError::Malformed(s.trim().to_string()))?;

        let count = if count_part.is_empty() {
            1
        } else {
            count_part
                .parse::<u32>()
                .map_err(|_| DiceError::InvalidCount(count_part.to_string()))?
        };
        if count == 0 || count > MAX_DICE {
            return Err(DiceError::InvalidCount(count_part.to_string()));
        }

        let (sides_part, modifier) = match rest.find(|c| c == '+' || c == '-') {
            Some(idx) => {
                let mod_part = &rest[idx..];
                let modifier = mod_part
                    .parse::<i32>()
                    .map_err(|_| DiceError::InvalidModifier(mod_part.to_string()))?;
                (&rest[..idx], modifier)
            }
            None => (rest, 0),
        };

        let sides = sides_part
            .parse::<u32>()
            .map_err(|_| DiceError::InvalidSides(sides_part.to_string()))?;
        if !(2..=MAX_SIDES).contains(&sides) {
            return Err(DiceError::InvalidSides(sides_part.to_string()));
        }

        Ok(DiceExpr {
            count,
            sides,
            modifier,
        })
    }
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.count != 1 {
            write!(f, "{}", self.count)?;
        }
        write!(f, "d{}", self.sides)?;
        match self.modifier {
            0 => Ok(()),
            m if m > 0 => write!(f, "+{}", m),
            m => write!(f, "{}", m),
        }
    }
}

/// The outcome of rolling a [`DiceExpr`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollResult {
    pub rolls: Vec<u32>,
    pub modifier: i32,
    pub total: i32,
}

impl fmt::Display for RollResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rolls: Vec<String> = self.rolls.iter().map(|r| r.to_string()).collect();
        write!(f, "[{}]", rolls.join(", "))?;
        match self.modifier {
            0 => {}
            m if m > 0 => write!(f, " + {}", m)?,
            m => write!(f, " - {}", -m)?,
        }
        write!(f, " = {}", self.total)
    }
}

/// A source of die rolls. Implementations must return a value in `1..=sides`.
pub trait Roller {
    fn roll_die(&mut self, sides: u32) -> u32;
}

/// A small, dependency-free pseudo-random roller. Good enough for dice.
#[derive(Debug, Clone)]
pub struct XorShiftRoller {
    state: u64,
}

impl XorShiftRoller {
    pub fn new(seed: u64) -> Self {
        // xorshift must never have a zero state.
        let state = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        XorShiftRoller { state }
    }

    pub fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        Self::new(nanos)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
}

impl Roller for XorShiftRoller {
    fn roll_die(&mut self, sides: u32) -> u32 {
        (self.next_u64() % sides as u64) as u32 + 1
    }
}

/// Parse initiative input that is either a plain integer (`14`) or a dice
/// expression (`d20+3`), rolling it if necessary.
pub fn parse_initiative_with<R: Roller + ?Sized>(
    input: &str,
    roller: &mut R,
) -> Result<i32, DiceError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DiceError::Empty);
    }
    if let Ok(value) = trimmed.parse::<i32>() {
        return Ok(value);
    }
    let expr: DiceExpr = trimmed.parse()?;
    Ok(expr.roll_with(roller).total)
}

/// Convenience wrapper around [`parse_initiative_with`] using a random roller.
pub fn parse_initiative(input: &str) -> Result<i32, DiceError> {
    parse_initiative_with(input, &mut XorShiftRoller::from_time())
}

/// Roll a dice expression string and return the total.
pub fn roll(expr: &str) -> Result<i32, DiceError> {
    Ok(expr.parse::<DiceExpr>()?.roll().total)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Always rolls the same face (clamped to the die size).
    struct FixedRoller(u32);

    impl Roller for FixedRoller {
        fn roll_die(&mut self, sides: u32) -> u32 {
            self.0.min(sides)
        }
    }

    #[test]
    fn parses_simple_die() {
        let expr: DiceExpr = "d20".parse().unwrap();
        assert_eq!(expr, DiceExpr { count: 1, sides: 20, modifier: 0 });
    }

    #[test]
    fn parses_count_and_modifiers() {
        let plus: DiceExpr = "2d6+3".parse().unwrap();
        assert_eq!(plus, DiceExpr { count: 2, sides: 6, modifier: 3 });
        let minus: DiceExpr = " D20 - 1 ".parse().unwrap();
        assert_eq!(minus, DiceExpr { count: 1, sides: 20, modifier: -1 });
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!("".parse::<DiceExpr>(), Err(DiceError::Empty));
        assert!(matches!("abc".parse::<DiceExpr>(), Err(DiceError::Malformed(_))));
        assert!(matches!("0d6".parse::<DiceExpr>(), Err(DiceError::InvalidCount(_))));
        assert!(matches!("d1".parse::<DiceExpr>(), Err(DiceError::InvalidSides(_))));
        assert!(matches!("d20+x".parse::<DiceExpr>(), Err(DiceError::InvalidModifier(_))));
    }

    #[test]
    fn display_round_trips() {
        for s in ["d20", "2d6+3", "d8-2"] {
            let expr: DiceExpr = s.parse().unwrap();
            assert_eq!(expr.to_string(), s);
        }
    }

    #[test]
    fn roll_with_fixed_roller() {
        let expr: DiceExpr = "2d6+3".parse().unwrap();
        let result = expr.roll_with(&mut FixedRoller(4));
        assert_eq!(result.rolls, vec![4, 4]);
        assert_eq!(result.total, 11);
        assert_eq!(result.to_string(), "[4, 4] + 3 = 11");
    }

    #[test]
    fn initiative_accepts_numbers_and_dice() {
        let mut roller = FixedRoller(10);
        assert_eq!(parse_initiative_with("17", &mut roller), Ok(17));
        assert_eq!(parse_initiative_with("-2", &mut roller), Ok(-2));
        assert_eq!(parse_initiative_with("d20+3", &mut roller), Ok(13));
    }

    #[test]
    fn xorshift_stays_in_range() {
        let mut roller = XorShiftRoller::new(42);
        for _ in 0..1000 {
            let r = roller.roll_die(20);
            assert!((1..=20).contains(&r));
        }
    }
}
