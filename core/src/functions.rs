use crate::eval::{PRECISION, RM, abs_cmp, add, check, div, int, is_noise, mul, snap_integer};
use crate::{AngleUnit, CalcError, Engine, Number};

const FUNCTIONS: &[&str] = &[
    "sqrt", "cbrt", "root", "abs", "round", "floor", "ceil", "sin", "cos", "tan", "asin", "acos",
    "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "ln", "log", "log2", "logb", "exp",
];

const CONSTANTS: &[&str] = &[
    "pi", "e", "tau", "phi", "c", "h", "G", "g0", "qe", "NA", "kB", "me", "mp", "R",
];

/// Function names are accepted in any case.
pub fn is_function(name: &str) -> bool {
    FUNCTIONS.contains(&name.to_ascii_lowercase().as_str())
}

/// Constant names are case sensitive.
pub fn is_constant(name: &str) -> bool {
    CONSTANTS.contains(&name)
}

/// Beyond these, the library result would be meaningless or enormous.
const MAX_ANGLE_EXPONENT: i32 = 128;
const MAX_EXP_ARGUMENT: u64 = 80_000;

fn require(valid: bool) -> Result<(), CalcError> {
    if valid {
        Ok(())
    } else {
        Err(CalcError::Domain)
    }
}

fn is_positive(x: &Number) -> bool {
    !x.is_zero() && !x.is_negative()
}

/// -1, 0 or 1 as |x| is below, at or above one.
fn against_one(x: &Number) -> i8 {
    abs_cmp(x, &int(1)).unwrap_or(0)
}

impl Engine {
    pub(crate) fn constant(&mut self, name: &str) -> Result<Number, CalcError> {
        let literal = match name {
            "pi" => return Ok(self.consts.pi(PRECISION, RM)),
            "tau" => return mul(&self.consts.pi(PRECISION, RM), &int(2)),
            "e" => return check(int(1).exp(PRECISION, RM, &mut self.consts)),
            "phi" => return div(&add(&int(1), &int(5).sqrt(PRECISION, RM))?, &int(2)),
            "c" => "299792458",
            "h" => "6.62607015e-34",
            "G" => "6.67430e-11",
            "g0" => "9.80665",
            "qe" => "1.602176634e-19",
            "NA" => "6.02214076e23",
            "kB" => "1.380649e-23",
            "me" => "9.1093837139e-31",
            "mp" => "1.67262192595e-27",
            "R" => "8.31446261815324",
            _ => return Err(CalcError::UnknownName(name.into())),
        };
        check(Number::parse(
            literal,
            astro_float::Radix::Dec,
            PRECISION,
            RM,
            &mut self.consts,
        ))
    }

    /// Size of half a turn in the given unit, when it is not radians.
    fn half_turn(angle: AngleUnit) -> Option<u64> {
        match angle {
            AngleUnit::Radians => None,
            AngleUnit::Degrees => Some(180),
            AngleUnit::Gradians => Some(200),
        }
    }

    fn radians_from(&mut self, x: &Number, angle: AngleUnit) -> Result<Number, CalcError> {
        let radians = match Self::half_turn(angle) {
            None => x.clone(),
            Some(half) => div(&mul(x, &self.consts.pi(PRECISION, RM))?, &int(half))?,
        };
        if !radians.is_zero() && radians.exponent().is_some_and(|e| e > MAX_ANGLE_EXPONENT) {
            return Err(CalcError::TooLarge);
        }
        Ok(radians)
    }

    fn angle_result(&mut self, radians: Number, angle: AngleUnit) -> Result<Number, CalcError> {
        let radians = check(radians)?;
        match Self::half_turn(angle) {
            None => Ok(radians),
            Some(half) => div(&mul(&radians, &int(half))?, &self.consts.pi(PRECISION, RM)),
        }
    }

    /// sin or cos, with the residue near zero removed.
    fn wave(&mut self, radians: &Number, cosine: bool) -> Result<Number, CalcError> {
        let v = if cosine {
            radians.cos(PRECISION, RM, &mut self.consts)
        } else {
            radians.sin(PRECISION, RM, &mut self.consts)
        };
        let v = check(v)?;
        // Below one radian, sin x is close to x and cos x to 1: nothing there
        // is residue. Above it, an inexact pi leaves a trace near the zeros.
        if against_one(radians) < 0 {
            return Ok(v);
        }
        Ok(if is_noise(&v, radians) { int(0) } else { v })
    }

    fn nth_root(&mut self, x: &Number, n: &Number) -> Result<Number, CalcError> {
        let n = snap_integer(n);
        require(!n.is_zero())?;
        let inverse = div(&int(1), &n)?;
        if x.is_negative() && !x.is_zero() {
            // Only odd integer roots of negative numbers are real.
            require(n.is_int() && !div(&n, &int(2))?.is_int())?;
            return Ok(self.power(&x.abs(), &inverse)?.neg());
        }
        self.power(x, &inverse)
    }

    pub(crate) fn call(
        &mut self,
        name: &str,
        args: &[Number],
        angle: AngleUnit,
    ) -> Result<Number, CalcError> {
        let arity = if matches!(name, "root" | "logb") {
            2
        } else {
            1
        };
        if args.len() != arity {
            return Err(CalcError::Syntax);
        }
        let x = &args[0];
        let (p, rm) = (PRECISION, RM);
        if matches!(name, "exp" | "sinh" | "cosh" | "tanh")
            && abs_cmp(x, &int(MAX_EXP_ARGUMENT)) == Some(1)
        {
            return match name {
                "exp" if x.is_negative() => Ok(int(0)),
                "tanh" if x.is_negative() => Ok(int(1).neg()),
                "tanh" => Ok(int(1)),
                _ => Err(CalcError::TooLarge),
            };
        }
        match name {
            "sqrt" => {
                require(!x.is_negative() || x.is_zero())?;
                check(x.sqrt(p, rm))
            }
            "cbrt" => self.nth_root(x, &int(3)),
            "root" => self.nth_root(x, &args[1]),
            "abs" => Ok(x.abs()),
            "floor" => Ok(snap_integer(x).floor()),
            "ceil" => Ok(snap_integer(x).ceil()),
            "round" => {
                // Halves go away from zero.
                let half = div(&int(1), &int(2))?;
                let up = snap_integer(&add(&x.abs(), &half)?).floor();
                Ok(if x.is_negative() { up.neg() } else { up })
            }
            "sin" | "cos" => {
                let radians = self.radians_from(x, angle)?;
                self.wave(&radians, name == "cos")
            }
            "tan" => {
                let radians = self.radians_from(x, angle)?;
                let cos = self.wave(&radians, true)?;
                require(!cos.is_zero())?;
                div(&self.wave(&radians, false)?, &cos)
            }
            "asin" | "acos" => {
                require(against_one(x) <= 0)?;
                let v = if name == "asin" {
                    x.asin(p, rm, &mut self.consts)
                } else {
                    x.acos(p, rm, &mut self.consts)
                };
                self.angle_result(v, angle)
            }
            "atan" => {
                let v = x.atan(p, rm, &mut self.consts);
                self.angle_result(v, angle)
            }
            "sinh" => check(x.sinh(p, rm, &mut self.consts)),
            "cosh" => check(x.cosh(p, rm, &mut self.consts)),
            "tanh" => check(x.tanh(p, rm, &mut self.consts)),
            "asinh" => check(x.asinh(p, rm, &mut self.consts)),
            "acosh" => {
                require(is_positive(x) && against_one(x) >= 0)?;
                check(x.acosh(p, rm, &mut self.consts))
            }
            "atanh" => {
                require(against_one(x) < 0)?;
                check(x.atanh(p, rm, &mut self.consts))
            }
            "ln" | "log" | "log2" => {
                require(is_positive(x))?;
                check(match name {
                    "ln" => x.ln(p, rm, &mut self.consts),
                    "log" => x.log10(p, rm, &mut self.consts),
                    _ => x.log2(p, rm, &mut self.consts),
                })
            }
            "logb" => {
                let base = &args[1];
                require(is_positive(x) && is_positive(base) && base.cmp(&int(1)) != Some(0))?;
                let top = check(x.ln(p, rm, &mut self.consts))?;
                div(&top, &check(base.ln(p, rm, &mut self.consts))?)
            }
            "exp" => check(x.exp(p, rm, &mut self.consts)),
            _ => Err(CalcError::UnknownName(name.into())),
        }
    }
}
