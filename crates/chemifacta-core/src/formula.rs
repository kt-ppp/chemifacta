//! Composition parser, not a molecular structure or chemical validity predictor.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::{element::ElementTable, units::MolarMass};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Formula {
    composition: BTreeMap<String, u32>,
    charge: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("formula error at byte {position}: {message}")]
pub struct FormulaError {
    pub position: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MolarMassError {
    #[error("unknown element: {0}")]
    UnknownElement(String),
    #[error("standard atomic weight is undefined for {0}")]
    UndefinedAtomicWeight(String),
    #[error("molar mass overflow")]
    Overflow,
}

impl Formula {
    /// Accept parentheses, square brackets, hydrates (`·`/`.`), and a final charge.
    /// Bare final signs mean ±1 (`NH4+`); charge magnitudes require `^`, except
    /// immediately after `]` (`[Fe(CN)6]4-`). `Fe3+` means Fe₃⁺; use `Fe^3+`.
    /// Input is trimmed; error offsets are UTF-8 bytes within the trimmed input.
    pub fn parse(input: &str, elements: &ElementTable) -> Result<Self, FormulaError> {
        let input = input.trim();
        if input.is_empty() || input.len() > 4096 {
            return Err(error(0, "expected 1..=4096 bytes of formula"));
        }
        let (body, charge) = split_charge(input)?;
        let mut parser = Parser {
            input: body,
            pos: 0,
            elements,
        };
        let mut composition = parser.sequence(None, 0)?;
        while parser.peek().is_some() {
            if !matches!(parser.peek(), Some('.' | '·')) {
                return Err(error(parser.pos, "expected hydrate separator"));
            }
            parser.advance();
            let multiplier = parser.number()?;
            let segment = parser.sequence(None, 0)?;
            merge(&mut composition, segment, multiplier, parser.pos)?;
        }
        Ok(Self {
            composition,
            charge,
        })
    }

    pub fn composition(&self) -> &BTreeMap<String, u32> {
        &self.composition
    }

    /// Integer net charge in elementary charges per formula unit, not coulombs.
    pub fn charge_number(&self) -> i32 {
        self.charge
    }

    /// Uses neutral-atom abridged weights and M_u ≈ 0.001 kg/mol.
    /// Electron mass, mass defects, isotope enrichment and uncertainty propagation
    /// are outside M1's model; see docs/core/M1.md.
    pub fn molar_mass(&self, elements: &ElementTable) -> Result<MolarMass, MolarMassError> {
        let mut grams_per_mol = 0.0;
        for (symbol, count) in &self.composition {
            let element = elements
                .get(symbol)
                .ok_or_else(|| MolarMassError::UnknownElement(symbol.clone()))?;
            let weight = element
                .atomic_weight
                .ok_or_else(|| MolarMassError::UndefinedAtomicWeight(symbol.clone()))?;
            grams_per_mol += weight * f64::from(*count);
        }
        let value = grams_per_mol * 0.001;
        if !value.is_finite() {
            return Err(MolarMassError::Overflow);
        }
        Ok(MolarMass(value))
    }
}

fn error(position: usize, message: impl Into<String>) -> FormulaError {
    FormulaError {
        position,
        message: message.into(),
    }
}

fn split_charge(input: &str) -> Result<(&str, i32), FormulaError> {
    if let Some(caret) = input.find('^') {
        let tail = &input[caret + 1..];
        let Some(sign) = tail.chars().last().filter(|c| matches!(c, '+' | '-')) else {
            return Err(error(caret, "charge must end in + or -"));
        };
        let magnitude = &tail[..tail.len() - 1];
        let charge = charge_magnitude(magnitude, caret + 1)?;
        return Ok((&input[..caret], if sign == '-' { -charge } else { charge }));
    }
    if let Some(sign) = input.chars().last().filter(|c| matches!(c, '+' | '-')) {
        let body = &input[..input.len() - 1];
        let digits_start = body.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let prefix = &body[..digits_start];
        let (body, magnitude) = if prefix.ends_with(']') && digits_start < body.len() {
            (
                prefix,
                charge_magnitude(&body[digits_start..], digits_start)?,
            )
        } else {
            (body, 1)
        };
        return Ok((body, if sign == '-' { -magnitude } else { magnitude }));
    }
    Ok((input, 0))
}

fn charge_magnitude(input: &str, position: usize) -> Result<i32, FormulaError> {
    if input.is_empty() {
        return Ok(1);
    }
    if !input.bytes().all(|c| c.is_ascii_digit()) || input.starts_with('0') {
        return Err(error(
            position,
            "expected positive integer charge without leading zeros",
        ));
    }
    input
        .parse::<i32>()
        .map_err(|_| error(position, "charge magnitude exceeds i32"))
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
    elements: &'a ElementTable,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn advance(&mut self) {
        if let Some(c) = self.peek() {
            self.pos += c.len_utf8();
        }
    }

    fn number(&mut self) -> Result<u32, FormulaError> {
        let start = self.pos;
        let mut value = 0_u32;
        while let Some(c) = self.peek().filter(|c| c.is_ascii_digit()) {
            // c is an ASCII digit, so this subtraction cannot underflow.
            value = value
                .checked_mul(10)
                .and_then(|n| n.checked_add(u32::from(c) - u32::from('0')))
                .ok_or_else(|| error(start, "atom count/multiplier exceeds u32"))?;
            self.advance();
        }
        if start == self.pos {
            return Ok(1);
        }
        if self.input.as_bytes().get(start) == Some(&b'0') {
            return Err(error(
                start,
                "expected positive integer without leading zeros",
            ));
        }
        Ok(value)
    }

    fn sequence(
        &mut self,
        closing: Option<char>,
        depth: usize,
    ) -> Result<BTreeMap<String, u32>, FormulaError> {
        if depth > 32 {
            return Err(error(self.pos, "nesting exceeds 32 levels"));
        }
        let mut result = BTreeMap::new();
        while let Some(c) = self.peek() {
            if Some(c) == closing || (closing.is_none() && matches!(c, '.' | '·')) {
                break;
            }
            let group = if matches!(c, '(' | '[') {
                self.advance();
                let expected = if c == '(' { ')' } else { ']' };
                let nested = self.sequence(Some(expected), depth + 1)?;
                if self.peek() != Some(expected) {
                    return Err(error(self.pos, format!("expected closing {expected}")));
                }
                self.advance();
                nested
            } else if c.is_ascii_uppercase() {
                let start = self.pos;
                self.advance();
                while self.peek().is_some_and(|c| c.is_ascii_lowercase()) {
                    self.advance();
                }
                let symbol = &self.input[start..self.pos];
                if self.elements.get(symbol).is_none() {
                    return Err(error(start, format!("unknown element {symbol}")));
                }
                BTreeMap::from([(symbol.to_owned(), 1)])
            } else {
                return Err(error(
                    self.pos,
                    format!("unexpected character {c:?}; expected element/group"),
                ));
            };
            let multiplier = self.number()?;
            merge(&mut result, group, multiplier, self.pos)?;
        }
        if result.is_empty() {
            return Err(error(self.pos, "empty formula, group, or hydrate segment"));
        }
        Ok(result)
    }
}

fn merge(
    target: &mut BTreeMap<String, u32>,
    source: BTreeMap<String, u32>,
    multiplier: u32,
    position: usize,
) -> Result<(), FormulaError> {
    for (symbol, count) in source {
        let value = target.entry(symbol).or_default();
        *value = count
            .checked_mul(multiplier)
            .and_then(|n| value.checked_add(n))
            .ok_or_else(|| error(position, "total atom count exceeds u32"))?;
    }
    Ok(())
}
