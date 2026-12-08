use crate::eval::{Engine, Number, RM, snap_integer};
use astro_float::Radix;

/// Integers up to this many digits are shown in full.
const FULL_INTEGER: i64 = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notation {
    Auto,
    Scientific,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormatOptions {
    /// Significant digits.
    pub digits: u8,
    pub notation: Notation,
    pub decimal: char,
}

impl Default for FormatOptions {
    fn default() -> Self {
        FormatOptions {
            digits: 12,
            notation: Notation::Auto,
            decimal: '.',
        }
    }
}

/// Rounds half up to `keep` digits; returns true if the exponent grew.
fn round(digits: &mut Vec<u8>, keep: usize) -> bool {
    if digits.len() <= keep {
        return false;
    }
    let up = digits[keep] >= 5;
    digits.truncate(keep);
    if up {
        for d in digits.iter_mut().rev() {
            if *d < 9 {
                *d += 1;
                return false;
            }
            *d = 0;
        }
        digits.insert(0, 1);
        digits.pop();
        return true;
    }
    false
}

impl Engine {
    /// Sign, significant digits and decimal exponent: d.ddd × 10^exponent.
    pub(crate) fn decimal(&mut self, n: &Number) -> (bool, String, i64) {
        let text = n
            .format(Radix::Dec, RM, &mut self.consts)
            .expect("memory to format a number");
        let negative = text.starts_with('-');
        let text = text.trim_start_matches('-');
        let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
        let point = mantissa.find('.').unwrap_or(mantissa.len()) as i64;
        let all: String = mantissa.chars().filter(char::is_ascii_digit).collect();
        let significant = all.trim_start_matches('0');
        let leading = (all.len() - significant.len()) as i64;
        let exponent = exponent.parse::<i64>().unwrap_or(0) + point - 1 - leading;
        (negative, significant.to_string(), exponent)
    }

    pub fn format(&mut self, n: &Number, o: &FormatOptions) -> String {
        if n.is_zero() {
            return "0".into();
        }
        let snapped = snap_integer(n);
        let integer = !snapped.is_zero() && snapped.is_int();
        let (negative, digits, mut exponent) = self.decimal(if integer { &snapped } else { n });
        let mut digits: Vec<u8> = digits.bytes().map(|b| b - b'0').collect();
        let mut keep = i64::from(o.digits.max(1));
        if integer && o.notation == Notation::Auto && exponent < FULL_INTEGER {
            keep = keep.max(exponent + 1);
        }
        if round(&mut digits, keep as usize) {
            exponent += 1;
        }
        while digits.len() > 1 && digits.last() == Some(&0) {
            digits.pop();
        }
        let digits: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
        let sign = if negative { "-" } else { "" };
        let scientific =
            o.notation == Notation::Scientific || !(-9..FULL_INTEGER).contains(&exponent);

        let body = if scientific {
            let (first, rest) = digits.split_at(1);
            let point = if rest.is_empty() { "" } else { "." };
            format!("{first}{point}{rest}e{exponent}")
        } else if exponent < 0 {
            let zeros = "0".repeat((-exponent - 1) as usize);
            format!("0.{zeros}{digits}")
        } else {
            let whole = exponent as usize + 1;
            if digits.len() <= whole {
                format!("{digits}{}", "0".repeat(whole - digits.len()))
            } else {
                format!("{}.{}", &digits[..whole], &digits[whole..])
            }
        };
        format!("{sign}{body}").replace('.', &o.decimal.to_string())
    }
}
