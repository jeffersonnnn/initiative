//! Dice expression parsing and rolling.
//!
//! Supports expressions of the form `NdS+M`, where the count `N` and the
//! modifier `M` are optional. Examples: `d20`, `d20+3`, `2d6-1`, `1d8 + 2`.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

/// Upper bound on dice count to keep rolls sane.
const MAX_DICE: u32 = 100;
/// Upper bound on die size.
const MAX_SIDES: u32 = 1000;

/// A parsed dice expression such as `2d6+3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiceExpr {
    pub count: u32,
    pub sides: u32,
    pub modifier: i32,
}

/// Errors that can occur while parsing a dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    MissingD,
    InvalidCount(String),
    InvalidSides(String),
    InvalidModifier(String),
    OutOfRange,
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "dice expression is empty"),
            DiceError::MissingD => write!(f, "expected a 'd' in dice expression (e.g. d20+3)"),
            DiceError::InvalidCount(s) => write!(f, "invalid dice count '{}'", s),
            DiceError::InvalidSides(s) => write!(f, "invalid die size '{}'", s),
            DiceError::InvalidModifier(s) => write!(f, "invalid modifier '{}'", s),
            DiceError::OutOfRange => write!(
                f,
                "dice out of range (max {} dice, 2..={} sides)",
                MAX_DICE, MAX_SIDES
            ),
        }
    }
}

impl std::error::Error for DiceError {}

impl FromStr for DiceExpr {
    type Err = DiceError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let s: String = input
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        if s.is_empty() {
            return Err(DiceError::Empty);
        }

        let d_pos = s.find('d').ok_or(DiceError::MissingD)?;
        let (count_str, rest) = s.split_at(d_pos);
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
            Some(i) => rest.split_at(i),
            None => (rest, ""),
        };

        let sides = sides_str
            .parse::<u32>()
            .map_err(|_| DiceError::InvalidSides(sides_str.to_string()))?;

        let modifier = if mod_str.is_empty() {
            0
        } else {
            let digits = mod_str.trim_start_matches(['+', '-']);
            // Reject things like "++3" or "+-3"
            if mod_str.len() - digits.len() != 1 {
                return Err(DiceError::InvalidModifier(mod_str.to_string()));
            }
            mod_str
                .parse::<i32>()
                .map_err(|_| DiceError::InvalidModifier(mod_str.to_string()))?
        };

        if count == 0 || count > MAX_DICE || sides < 2 || sides > MAX_SIDES {
            return Err(DiceError::OutOfRange);
        }

        Ok(DiceExpr { count, sides, modifier })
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

/// The outcome of rolling a dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roll {
    pub expr: DiceExpr,
    pub rolls: Vec<u32>,
    pub total: i32,
}

impl fmt::Display for Roll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let faces: Vec<String> = self.rolls.iter().map(|r| r.to_string()).collect();
        write!(f, "{} = [{}]", self.expr, faces.join(", "))?;
        match self.expr.modifier {
            0 => {}
            m if m > 0 => write!(f, " + {}", m)?,
            m => write!(f, " - {}", -m)?,
        }
        write!(f, " = {}", self.total)
    }
}

/// A source of random die faces. Abstracted so tests can be deterministic.
pub trait DieRoller {
    /// Return a value in `1..=sides`.
    fn roll_die(&mut self, sides: u32) -> u32;
}

/// Small xorshift64* generator. Not cryptographic, but plenty for dice.
pub struct XorShift {
    state: u64,
}

impl XorShift {
    pub fn new(seed: u64) -> Self {
        // State must never be zero.
        XorShift { state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed } }
    }

    /// Seed from the system clock.
    pub fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        XorShift::new(nanos ^ 0xA076_1D64_78BD_642F)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl DieRoller for XorShift {
    fn roll_die(&mut self, sides: u32) -> u32 {
        // Rejection sampling to avoid modulo bias.
        let sides = sides as u64;
        let zone = u64::MAX - (u64::MAX % sides);
        loop {
            let v = self.next_u64();
            if v < zone {
                return (v % sides) as u32 + 1;
            }
        }
    }
}

impl DiceExpr {
    /// Roll this expression using the provided die roller.
    pub fn roll_with<R: DieRoller>(&self, rng: &mut R) -> Roll {
        let rolls: Vec<u32> = (0..self.count).map(|_| rng.roll_die(self.sides)).collect();
        let sum: i32 = rolls.iter().map(|&r| r as i32).sum();
        Roll { expr: *self, rolls, total: sum + self.modifier }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Vec<u32>);

    impl DieRoller for Fixed {
        fn roll_die(&mut self, _sides: u32) -> u32 {
            self.0.remove(0)
        }
    }

    #[test]
    fn parses_simple_d20() {
        let e: DiceExpr = "d20".parse().unwrap();
        assert_eq!(e, DiceExpr { count: 1, sides: 20, modifier: 0 });
    }

    #[test]
    fn parses_count_and_modifiers() {
        assert_eq!("2d6+3".parse::<DiceExpr>().unwrap().modifier, 3);
        assert_eq!("1d8-1".parse::<DiceExpr>().unwrap().modifier, -1);
        assert_eq!(" D20 + 5 ".parse::<DiceExpr>().unwrap().modifier, 5);
        assert_eq!("3d4".parse::<DiceExpr>().unwrap().count, 3);
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!("".parse::<DiceExpr>(), Err(DiceError::Empty));
        assert_eq!("20".parse::<DiceExpr>(), Err(DiceError::MissingD));
        assert!("d".parse::<DiceExpr>().is_err());
        assert!("xd20".parse::<DiceExpr>().is_err());
        assert!("d20++3".parse::<DiceExpr>().is_err());
        assert_eq!("0d20".parse::<DiceExpr>(), Err(DiceError::OutOfRange));
        assert_eq!("d1".parse::<DiceExpr>(), Err(DiceError::OutOfRange));
    }

    #[test]
    fn display_round_trips() {
        for s in ["d20", "d20+3", "2d6-1", "4d8"] {
            assert_eq!(s.parse::<DiceExpr>().unwrap().to_string(), s);
        }
    }

    #[test]
    fn roll_totals_include_modifier() {
        let e: DiceExpr = "2d6+3".parse().unwrap();
        let r = e.roll_with(&mut Fixed(vec![4, 5]));
        assert_eq!(r.rolls, vec![4, 5]);
        assert_eq!(r.total, 12);
        assert_eq!(r.to_string(), "2d6+3 = [4, 5] + 3 = 12");
    }

    #[test]
    fn xorshift_stays_in_range() {
        let mut rng = XorShift::new(42);
        for _ in 0..10_000 {
            let v = rng.roll_die(20);
            assert!((1..=20).contains(&v));
        }
    }
}
