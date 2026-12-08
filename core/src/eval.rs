use crate::{BinOp, CalcError, Expr, functions};
use astro_float::{BigFloat, Consts, Error, RoundingMode};
use std::collections::BTreeMap;

pub type Number = BigFloat;

/// Bits of precision of every operation (about 77 decimal digits).
pub(crate) const PRECISION: usize = 256;
pub(crate) const RM: RoundingMode = RoundingMode::ToEven;
/// Differences below 2^-SNAP, relative to the operands, are rounding noise.
/// Close to PRECISION, so exact sums of numbers up to about 72 digits stay.
const SNAP: i32 = 240;
/// Largest binary exponent of a result; room for 10000!.
const MAX_EXPONENT: i32 = 120_000;
/// Above every result, so any result shown can be typed back.
const MAX_DECIMAL_EXPONENT: i64 = 40_000;
const MAX_FACTORIAL: u64 = 10_000;
/// Factorials from here on are kept, so typing after one stays fast.
const CACHED_FACTORIAL: u64 = 500;
const MAX_CACHED: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AngleUnit {
    Degrees,
    Radians,
    Gradians,
}

pub struct Env<'a> {
    pub angle: AngleUnit,
    pub vars: &'a BTreeMap<String, Number>,
    /// Full values of numbers inserted rounded, by their text as the lexer
    /// gives it ("0.333333333333").
    pub pins: &'a BTreeMap<String, Number>,
}

pub struct Engine {
    pub(crate) consts: Consts,
    factorials: BTreeMap<u64, Number>,
}

pub(crate) fn int(n: u64) -> Number {
    BigFloat::from_u64(n, PRECISION)
}

/// Turns library failures into errors, and keeps magnitudes printable.
pub(crate) fn check(v: Number) -> Result<Number, CalcError> {
    if v.is_nan() {
        return Err(match v.err() {
            Some(Error::DivisionByZero) => CalcError::DivisionByZero,
            Some(Error::ExponentOverflow(_)) => CalcError::TooLarge,
            _ => CalcError::Domain,
        });
    }
    if v.is_inf() {
        return Err(CalcError::TooLarge);
    }
    match v.exponent() {
        Some(e) if !v.is_zero() && e > MAX_EXPONENT => Err(CalcError::TooLarge),
        Some(e) if !v.is_zero() && e < -MAX_EXPONENT => Ok(int(0)),
        _ => Ok(v),
    }
}

/// Compares magnitudes. `BigFloat::abs_cmp` in astro-float 0.9 keeps the sign.
pub(crate) fn abs_cmp(a: &Number, b: &Number) -> Option<i8> {
    a.abs().cmp(&b.abs()).map(|o| o.signum() as i8)
}

/// True when `v` is negligible next to `scale`.
pub(crate) fn is_noise(v: &Number, scale: &Number) -> bool {
    if v.is_zero() {
        return true;
    }
    let scale = if scale.is_zero() {
        0
    } else {
        scale.exponent().unwrap_or(0)
    };
    v.exponent().is_some_and(|e| e < scale.saturating_sub(SNAP))
}

/// Rounds away the noise of a value that should be an integer.
pub(crate) fn snap_integer(v: &Number) -> Number {
    let nearest = v
        .abs()
        .add(&int(1).div(&int(2), PRECISION, RM), PRECISION, RM)
        .floor();
    let nearest = if v.is_negative() {
        nearest.neg()
    } else {
        nearest
    };
    let one = int(1);
    let scale = if abs_cmp(v, &one) == Some(1) { v } else { &one };
    if is_noise(&v.sub(&nearest, PRECISION, RM), scale) {
        nearest
    } else {
        v.clone()
    }
}

pub(crate) fn add(a: &Number, b: &Number) -> Result<Number, CalcError> {
    let sum = check(a.add(b, PRECISION, RM))?;
    let scale = if abs_cmp(a, b) == Some(1) { a } else { b };
    Ok(if is_noise(&sum, scale) { int(0) } else { sum })
}

pub(crate) fn mul(a: &Number, b: &Number) -> Result<Number, CalcError> {
    check(a.mul(b, PRECISION, RM))
}

pub(crate) fn div(a: &Number, b: &Number) -> Result<Number, CalcError> {
    if b.is_zero() {
        return Err(CalcError::DivisionByZero);
    }
    check(a.div(b, PRECISION, RM))
}

/// Remainder with the sign of the dividend, computed exactly.
fn modulo(a: &Number, b: &Number) -> Result<Number, CalcError> {
    if b.is_zero() {
        return Err(CalcError::DivisionByZero);
    }
    let rest = check(a.rem(b))?;
    // "1 mod 0.1": 0.1 is not exact in binary, so the remainder is a trace
    // or 0.1 minus a trace. Both are zero.
    let gap = add(&rest.abs(), &b.abs().neg())?;
    if is_noise(&rest, b) || gap.is_zero() {
        return Ok(int(0));
    }
    Ok(rest)
}

fn factorial(v: &Number, engine: &mut Engine) -> Result<Number, CalcError> {
    let v = snap_integer(v);
    if v.is_negative() && !v.is_zero() || !(v.is_zero() || v.is_int()) {
        return Err(CalcError::Domain);
    }
    let n = engine.as_integer(&v).filter(|&n| n <= MAX_FACTORIAL);
    let n = n.ok_or(CalcError::TooLarge)?;
    if let Some(known) = engine.factorials.get(&n) {
        return Ok(known.clone());
    }
    let mut product = int(1);
    for i in 2..=n {
        product = mul(&product, &int(i))?;
    }
    if n >= CACHED_FACTORIAL {
        if engine.factorials.len() >= MAX_CACHED {
            engine.factorials.clear();
        }
        engine.factorials.insert(n, product.clone());
    }
    Ok(product)
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Engine {
        Engine {
            consts: Consts::new().expect("memory for the constants cache"),
            factorials: BTreeMap::new(),
        }
    }

    /// The value of a non-negative integer that fits in a `u64`.
    pub(crate) fn as_integer(&mut self, v: &Number) -> Option<u64> {
        if v.is_zero() {
            return Some(0);
        }
        if v.is_negative() || v.exponent()? > 64 {
            return None;
        }
        let (_, digits, exponent) = self.decimal(v);
        let length = usize::try_from(exponent).ok()? + 1;
        let mut text: String = digits.chars().take(length).collect();
        while text.len() < length {
            text.push('0');
        }
        text.parse().ok()
    }

    fn literal(&mut self, text: &str) -> Result<Number, CalcError> {
        if let Some((_, exponent)) = text.split_once('e') {
            let small = exponent
                .parse::<i64>()
                .is_ok_and(|e| e.abs() <= MAX_DECIMAL_EXPONENT);
            if !small {
                return Err(CalcError::TooLarge);
            }
        }
        check(BigFloat::parse(
            text,
            astro_float::Radix::Dec,
            PRECISION,
            RM,
            &mut self.consts,
        ))
    }

    pub(crate) fn power(&mut self, base: &Number, exp: &Number) -> Result<Number, CalcError> {
        let exp = snap_integer(exp);
        if exp.is_zero() {
            return Ok(int(1));
        }
        if base.is_zero() {
            return if exp.is_negative() {
                Err(CalcError::DivisionByZero)
            } else {
                Ok(int(0))
            };
        }
        let whole = exp.is_int();
        if base.is_negative() && !whole {
            return Err(CalcError::Domain);
        }
        let magnitude = base.abs();
        // Estimate the size of the result before computing it.
        let log = magnitude.log2(PRECISION, RM, &mut self.consts);
        let size = check(log.mul(&exp, PRECISION, RM))?;
        if abs_cmp(&size, &int(MAX_EXPONENT as u64)) == Some(1) {
            return if size.is_negative() {
                Ok(int(0))
            } else {
                Err(CalcError::TooLarge)
            };
        }
        let small = if whole {
            self.as_integer(&exp.abs())
                .and_then(|n| usize::try_from(n).ok())
        } else {
            None
        };
        let result = match small {
            Some(n) if exp.is_negative() => {
                div(&int(1), &check(magnitude.powi(n, PRECISION, RM))?)?
            }
            Some(n) => check(magnitude.powi(n, PRECISION, RM))?,
            None => check(magnitude.pow(&exp, PRECISION, RM, &mut self.consts))?,
        };
        let odd = whole && !exp.div(&int(2), PRECISION, RM).is_int();
        Ok(if base.is_negative() && odd {
            result.neg()
        } else {
            result
        })
    }

    pub fn eval(&mut self, e: &Expr, env: &Env) -> Result<Number, CalcError> {
        match e {
            Expr::Num(text) => match env.pins.get(text) {
                Some(full) => Ok(full.clone()),
                None => self.literal(text),
            },
            Expr::Name(name) => {
                if functions::is_constant(name) {
                    self.constant(name)
                } else {
                    env.vars
                        .get(name)
                        .cloned()
                        .ok_or_else(|| CalcError::UnknownName(name.clone()))
                }
            }
            Expr::Neg(inner) => Ok(self.eval(inner, env)?.neg()),
            Expr::Percent(inner) => div(&self.eval(inner, env)?, &int(100)),
            Expr::Factorial(inner) => {
                let v = self.eval(inner, env)?;
                factorial(&v, self)
            }
            Expr::Binary(op, lhs, rhs) => {
                let a = self.eval(lhs, env)?;
                let b = self.eval(rhs, env)?;
                match op {
                    BinOp::Add => add(&a, &b),
                    BinOp::Sub => add(&a, &b.neg()),
                    BinOp::Mul => mul(&a, &b),
                    BinOp::Div => div(&a, &b),
                    BinOp::Mod => modulo(&a, &b),
                    BinOp::Pow => self.power(&a, &b),
                    BinOp::AddPct => div(&mul(&a, &add(&int(100), &b)?)?, &int(100)),
                    BinOp::SubPct => div(&mul(&a, &add(&int(100), &b.neg())?)?, &int(100)),
                }
            }
            Expr::Call(name, args) => {
                let values = args
                    .iter()
                    .map(|a| self.eval(a, env))
                    .collect::<Result<Vec<_>, _>>()?;
                self.call(name, &values, env.angle)
            }
        }
    }
}
