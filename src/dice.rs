//! Dice expression parsing and rolling.
//!
//! Supports expressions such as `d20`, `1d20+3`, `2d6-1`, `D20 + 2` and
//! plain flat numbers like `14`.

use std::fmt;
use std::str::FromStr;

use rand::Rng;

/// Upper bound on the number of dice in a single expression.
const MAX_DICE: u32 = 100;
/// Upper bound on the number of sides on a single die.
const MAX_SIDES: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    InvalidCount(String),
    InvalidSides(String),
    InvalidModifier(String),
    TooManyDice(u32),
    TooManySides(u32),
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "empty dice expression"),
            DiceError::InvalidCount(s) => write!(f, "invalid dice count '{}'", s),
            DiceError::InvalidSides(s) => write!(f, "invalid number of sides '{}'", s),
            DiceError::InvalidModifier(s) => write!(f, "invalid modifier '{}'", s),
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

impl DiceExpr {
    /// Returns true when the expression is a flat value with no dice.
    pub fn is_flat(&self) -> bool {
        self.count == 0
    }

    /// Roll the expression and return the total.
    pub fn roll<R: Rng + ?Sized>(&self, rng: &mut R) -> i32 {
        self.roll_detailed(rng).1
    }

    /// Roll the expression, returning individual die results and the total.
    pub fn roll_detailed<R: Rng + ?Sized>(&self, rng: &mut R) -> (Vec<u32>, i32) {
        let rolls: Vec<u32> = (0..self.count)
            .map(|_| rng.gen_range(1..=self.sides))
            .collect();
        // Sum in i64 so large pools combined with modifiers cannot overflow.
        let sum: i64 = rolls.iter().map(|&r| r as i64).sum::<i64>() + self.modifier as i64;
        let total = sum.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        (rolls, total)
    }
}

fn parse_modifier(raw: &str) -> Result<i32, DiceError> {
    // `raw` always starts with '+' or '-'. i32::from_str handles both signs,
    // but rejects a bare sign, which is what we want.
    raw.parse::<i32>()
        .map_err(|_| DiceError::InvalidModifier(raw.to_string()))
}

impl FromStr for DiceExpr {
    type Err = DiceError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        // Normalise: drop all whitespace and lowercase so `D20 + 3` works.
        let s: String = input
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();

        if s.is_empty() {
            return Err(DiceError::Empty);
        }

        let Some(d_pos) = s.find('d') else {
            // Flat number such as `14` or `-1`.
            let value = s
                .parse::<i32>()
                .map_err(|_| DiceError::InvalidModifier(s.clone()))?;
            return Ok(DiceExpr { count: 0, sides: 0, modifier: value });
        };

        let count_str = &s[..d_pos];
        let rest = &s[d_pos + 1..];

        let count = if count_str.is_empty() {
            1
        } else {
            count_str
                .parse::<u32>()
                .map_err(|_| DiceError::InvalidCount(count_str.to_string()))?
        };
        if count == 0 {
            return Err(DiceError::InvalidCount(count_str.to_string()));
        }
        if count > MAX_DICE {
            return Err(DiceError::TooManyDice(count));
        }

        // Previously only '+' was recognised, so `d20-1` failed to parse.
        let (sides_str, modifier) = match rest.find(|c| c == '+' || c == '-') {
            Some(pos) => (&rest[..pos], parse_modifier(&rest[pos..])?),
            None => (rest, 0),
        };

        let sides = sides_str
            .parse::<u32>()
            .map_err(|_| DiceError::InvalidSides(sides_str.to_string()))?;
        if sides == 0 {
            return Err(DiceError::InvalidSides(sides_str.to_string()));
        }
        if sides > MAX_SIDES {
            return Err(DiceError::TooManySides(sides));
        }

        Ok(DiceExpr { count, sides, modifier })
    }
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_flat() {
            return write!(f, "{}", self.modifier);
        }
        write!(f, "{}d{}", self.count, self.sides)?;
        match self.modifier {
            0 => Ok(()),
            m if m > 0 => write!(f, "+{}", m),
            m => write!(f, "{}", m),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn parse(s: &str) -> DiceExpr {
        s.parse().expect("should parse")
    }

    #[test]
    fn parses_basic_forms() {
        assert_eq!(parse("d20"), DiceExpr { count: 1, sides: 20, modifier: 0 });
        assert_eq!(parse("1d20+3"), DiceExpr { count: 1, sides: 20, modifier: 3 });
        assert_eq!(parse("2d6"), DiceExpr { count: 2, sides: 6, modifier: 0 });
    }

    #[test]
    fn parses_negative_modifier() {
        assert_eq!(parse("d20-1"), DiceExpr { count: 1, sides: 20, modifier: -1 });
        assert_eq!(parse("2d8-12"), DiceExpr { count: 2, sides: 8, modifier: -12 });
    }

    #[test]
    fn ignores_case_and_whitespace() {
        assert_eq!(parse(" D20 + 2 "), DiceExpr { count: 1, sides: 20, modifier: 2 });
        assert_eq!(parse("1 d 20 - 2"), DiceExpr { count: 1, sides: 20, modifier: -2 });
    }

    #[test]
    fn parses_flat_values() {
        assert!(parse("14").is_flat());
        assert_eq!(parse("-1").modifier, -1);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!("".parse::<DiceExpr>(), Err(DiceError::Empty));
        assert!("d".parse::<DiceExpr>().is_err());
        assert!("0d6".parse::<DiceExpr>().is_err());
        assert!("d0".parse::<DiceExpr>().is_err());
        assert!("d20+".parse::<DiceExpr>().is_err());
        assert!("d20+-3".parse::<DiceExpr>().is_err());
        assert!("abc".parse::<DiceExpr>().is_err());
        assert_eq!("101d6".parse::<DiceExpr>(), Err(DiceError::TooManyDice(101)));
    }

    #[test]
    fn rolls_stay_in_range() {
        let mut rng = StdRng::seed_from_u64(42);
        let expr = parse("d20-1");
        for _ in 0..1000 {
            let total = expr.roll(&mut rng);
            assert!((0..=19).contains(&total), "got {}", total);
        }
    }

    #[test]
    fn flat_roll_returns_modifier() {
        let mut rng = StdRng::seed_from_u64(7);
        assert_eq!(parse("15").roll(&mut rng), 15);
    }

    #[test]
    fn display_round_trips() {
        for s in ["1d20", "1d20+3", "2d6-1", "12"] {
            assert_eq!(parse(s).to_string(), s);
        }
    }
}
