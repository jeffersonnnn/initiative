//! Dice expression parsing and rolling.
//!
//! Supports expressions such as `d20`, `d20+3`, `2d6 - 1`, and `1d8+1d4+2`.
//! Expressions are parsed once into a [`DiceExpr`], which can then be rolled
//! any number of times or inspected for its minimum and maximum values.

use std::fmt;
use std::str::FromStr;

use rand::Rng;

/// Upper bound on the number of dice in a single term, to guard against
/// accidental expressions like `99999999d6`.
pub const MAX_DICE: u32 = 1000;

/// Errors that can occur while parsing a dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    /// The expression was empty or contained only whitespace.
    Empty,
    /// A character that is not part of the dice grammar was encountered.
    UnexpectedChar { ch: char, pos: usize },
    /// A number was expected but not found (e.g. `2d` or a trailing `+`).
    MissingNumber { pos: usize },
    /// A die with zero sides was requested (`d0`).
    ZeroSides,
    /// More than [`MAX_DICE`] dice were requested in a single term.
    TooManyDice(u32),
    /// A number in the expression did not fit in the supported range.
    Overflow,
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "dice expression is empty"),
            DiceError::UnexpectedChar { ch, pos } => {
                write!(f, "unexpected character '{}' at position {}", ch, pos)
            }
            DiceError::MissingNumber { pos } => {
                write!(f, "expected a number at position {}", pos)
            }
            DiceError::ZeroSides => write!(f, "dice must have at least one side"),
            DiceError::TooManyDice(n) => {
                write!(f, "too many dice ({}), maximum is {}", n, MAX_DICE)
            }
            DiceError::Overflow => write!(f, "number in dice expression is too large"),
        }
    }
}

impl std::error::Error for DiceError {}

/// A single additive component of a dice expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Term {
    Dice { count: u32, sides: u32 },
    Flat(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SignedTerm {
    negative: bool,
    term: Term,
}

impl SignedTerm {
    fn apply(&self, value: i64) -> i64 {
        if self.negative {
            -value
        } else {
            value
        }
    }
}

/// A parsed dice expression, e.g. `1d20+3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiceExpr {
    terms: Vec<SignedTerm>,
}

impl DiceExpr {
    /// Parses a dice expression. Equivalent to `input.parse::<DiceExpr>()`.
    pub fn parse(input: &str) -> Result<Self, DiceError> {
        input.parse()
    }

    /// Rolls the expression using the supplied random number generator.
    pub fn roll<R: Rng + ?Sized>(&self, rng: &mut R) -> i32 {
        let total: i64 = self
            .terms
            .iter()
            .map(|t| {
                let value = match t.term {
                    Term::Dice { count, sides } => (0..count)
                        .map(|_| i64::from(rng.gen_range(1..=sides)))
                        .sum(),
                    Term::Flat(n) => i64::from(n),
                };
                t.apply(value)
            })
            .sum();
        clamp_to_i32(total)
    }

    /// Rolls the expression using the thread-local random number generator.
    pub fn roll_default(&self) -> i32 {
        self.roll(&mut rand::thread_rng())
    }

    /// The smallest value this expression can produce.
    pub fn min(&self) -> i32 {
        self.bound(false)
    }

    /// The largest value this expression can produce.
    pub fn max(&self) -> i32 {
        self.bound(true)
    }

    /// Returns `true` if the expression contains no dice and always yields the
    /// same value.
    pub fn is_constant(&self) -> bool {
        self.terms.iter().all(|t| matches!(t.term, Term::Flat(_)))
    }

    fn bound(&self, want_max: bool) -> i32 {
        let total: i64 = self
            .terms
            .iter()
            .map(|t| {
                // A subtracted term contributes its low end to the maximum
                // and its high end to the minimum.
                let high = want_max != t.negative;
                let value = match t.term {
                    Term::Dice { count, sides } => {
                        let per_die = if high { i64::from(sides) } else { 1 };
                        i64::from(count) * per_die
                    }
                    Term::Flat(n) => i64::from(n),
                };
                t.apply(value)
            })
            .sum();
        clamp_to_i32(total)
    }
}

fn clamp_to_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl FromStr for DiceExpr {
    type Err = DiceError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let chars: Vec<char> = input.chars().filter(|c| !c.is_whitespace()).collect();
        if chars.is_empty() {
            return Err(DiceError::Empty);
        }

        let mut parser = Parser { chars: &chars, pos: 0 };
        let mut terms = Vec::new();
        let mut negative = parser.eat_sign().unwrap_or(false);

        loop {
            let term = parser.term()?;
            terms.push(SignedTerm { negative, term });

            if parser.peek().is_none() {
                break;
            }
            negative = match parser.eat_sign() {
                Some(neg) => neg,
                None => return Err(parser.unexpected()),
            };
        }

        Ok(DiceExpr { terms })
    }
}

impl fmt::Display for DiceExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, t) in self.terms.iter().enumerate() {
            if t.negative {
                write!(f, "-")?;
            } else if i > 0 {
                write!(f, "+")?;
            }
            match t.term {
                Term::Dice { count, sides } => write!(f, "{}d{}", count, sides)?,
                Term::Flat(n) => write!(f, "{}", n)?,
            }
        }
        Ok(())
    }
}

/// Minimal recursive-descent parser over whitespace-stripped input.
struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn unexpected(&self) -> DiceError {
        match self.peek() {
            Some(ch) => DiceError::UnexpectedChar { ch, pos: self.pos },
            None => DiceError::MissingNumber { pos: self.pos },
        }
    }

    /// Consumes a leading `+` or `-`, returning `Some(true)` for negative.
    fn eat_sign(&mut self) -> Option<bool> {
        match self.peek() {
            Some('+') => {
                self.advance();
                Some(false)
            }
            Some('-') => {
                self.advance();
                Some(true)
            }
            _ => None,
        }
    }

    /// Parses an unsigned decimal number, if one is present.
    fn number(&mut self) -> Result<Option<u32>, DiceError> {
        let mut value: Option<u32> = None;
        while let Some(digit) = self.peek().and_then(|c| c.to_digit(10)) {
            let acc = value.unwrap_or(0);
            value = Some(
                acc.checked_mul(10)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or(DiceError::Overflow)?,
            );
            self.advance();
        }
        Ok(value)
    }

    /// Parses either `NdM`, `dM`, or a flat number `N`.
    fn term(&mut self) -> Result<Term, DiceError> {
        let count = self.number()?;

        if matches!(self.peek(), Some('d') | Some('D')) {
            self.advance();
            let sides = self
                .number()?
                .ok_or(DiceError::MissingNumber { pos: self.pos })?;
            if sides == 0 {
                return Err(DiceError::ZeroSides);
            }
            let count = count.unwrap_or(1);
            if count > MAX_DICE {
                return Err(DiceError::TooManyDice(count));
            }
            return Ok(Term::Dice { count, sides });
        }

        match count {
            Some(n) => i32::try_from(n)
                .map(Term::Flat)
                .map_err(|_| DiceError::Overflow),
            None => Err(self.unexpected()),
        }
    }
}

/// Convenience helper: parse and roll an expression in one step.
pub fn roll(expr: &str) -> Result<i32, DiceError> {
    Ok(DiceExpr::parse(expr)?.roll_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn parses_simple_initiative() {
        let expr = DiceExpr::parse("d20+3").unwrap();
        assert_eq!(expr.to_string(), "1d20+3");
        assert_eq!(expr.min(), 4);
        assert_eq!(expr.max(), 23);
    }

    #[test]
    fn ignores_whitespace_and_case() {
        let expr = DiceExpr::parse(" 2D6 - 1 ").unwrap();
        assert_eq!(expr.to_string(), "2d6-1");
        assert_eq!(expr.min(), 1);
        assert_eq!(expr.max(), 11);
    }

    #[test]
    fn supports_multiple_dice_terms() {
        let expr = DiceExpr::parse("1d8+1d4+2").unwrap();
        assert_eq!(expr.min(), 4);
        assert_eq!(expr.max(), 14);
    }

    #[test]
    fn subtracted_dice_bounds_are_inverted() {
        let expr = DiceExpr::parse("10-1d4").unwrap();
        assert_eq!(expr.min(), 6);
        assert_eq!(expr.max(), 9);
    }

    #[test]
    fn flat_numbers_are_constant() {
        let expr = DiceExpr::parse("15").unwrap();
        assert!(expr.is_constant());
        assert_eq!(expr.roll_default(), 15);
    }

    #[test]
    fn rolls_stay_within_bounds() {
        let expr = DiceExpr::parse("3d6+2").unwrap();
        let mut rng = StdRng::seed_from_u64(42);
        for _ in 0..500 {
            let r = expr.roll(&mut rng);
            assert!((expr.min()..=expr.max()).contains(&r));
        }
    }

    #[test]
    fn reports_errors() {
        assert_eq!(DiceExpr::parse("   "), Err(DiceError::Empty));
        assert_eq!(DiceExpr::parse("d0"), Err(DiceError::ZeroSides));
        assert_eq!(
            DiceExpr::parse("2d"),
            Err(DiceError::MissingNumber { pos: 2 })
        );
        assert_eq!(
            DiceExpr::parse("d20+"),
            Err(DiceError::MissingNumber { pos: 4 })
        );
        assert_eq!(
            DiceExpr::parse("d20x"),
            Err(DiceError::UnexpectedChar { ch: 'x', pos: 3 })
        );
        assert_eq!(
            DiceExpr::parse("5000d6"),
            Err(DiceError::TooManyDice(5000))
        );
        assert_eq!(
            DiceExpr::parse("99999999999"),
            Err(DiceError::Overflow)
        );
    }

    #[test]
    fn roll_helper_parses_and_rolls() {
        let value = roll("d20+3").unwrap();
        assert!((4..=23).contains(&value));
        assert!(roll("nonsense").is_err());
    }
}
