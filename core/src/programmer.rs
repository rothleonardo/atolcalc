//! Integer arithmetic for programmer mode.
//!
//! A value is a bit pattern in a `u64`, cut to the word size. Arithmetic wraps
//! at that size on purpose. Precedence, lowest first: `or`, `xor`, `and`,
//! shifts, `+ -`, `* / mod`, then the unary `- ~ not`.

use crate::CalcError;

const MAX_TOKENS: usize = 1000;
const MAX_DEPTH: usize = 200;
const KEYWORDS: [&str; 6] = ["and", "or", "xor", "not", "mod", "ans"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    Bin,
    Oct,
    Dec,
    Hex,
}

impl Base {
    pub fn radix(self) -> u32 {
        match self {
            Base::Bin => 2,
            Base::Oct => 8,
            Base::Dec => 10,
            Base::Hex => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    /// 8, 16, 32 or 64.
    pub bits: u8,
    pub signed: bool,
}

impl Word {
    pub fn mask(self) -> u64 {
        u64::MAX >> (64 - u32::from(self.bits.clamp(1, 64)))
    }

    fn is_negative(self, value: u64) -> bool {
        self.signed && value & !(self.mask() >> 1) & self.mask() != 0
    }

    /// The value as a signed number, extending the sign bit of the word.
    fn extend(self, value: u64) -> i64 {
        let high = if self.is_negative(value) {
            !self.mask()
        } else {
            0
        };
        (value | high) as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    /// A number; `None` when it does not fit in 64 bits.
    Num(Option<u64>),
    Char(char),
    Ans,
    Plus,
    Minus,
    Star,
    Slash,
    Mod,
    And,
    Or,
    Xor,
    Not,
    ShiftLeft,
    ShiftRight,
    Open,
    Close,
}

/// A token and the range of characters it came from.
type Spanned = (Token, usize, usize);

fn keyword_at(chars: &[char], i: usize) -> Option<&'static str> {
    KEYWORDS.into_iter().find(|k| {
        k.chars().enumerate().all(|(n, c)| {
            chars
                .get(i + n)
                .is_some_and(|x| x.to_ascii_lowercase() == c)
        })
    })
}

/// True when the rest of the input is a keyword still being typed.
fn partial_keyword(chars: &[char], i: usize) -> bool {
    let rest: String = chars[i..].iter().collect::<String>().to_ascii_lowercase();
    KEYWORDS.iter().any(|k| k.starts_with(&rest))
}

fn number(chars: &[char], i: usize, base: Base) -> Result<(Token, usize), CalcError> {
    let prefixed = match (chars[i], chars.get(i + 1).map(char::to_ascii_lowercase)) {
        ('0', Some('x')) => Some(16),
        ('0', Some('o')) => Some(8),
        // In hexadecimal, "0b1" is a number: B is a digit.
        ('0', Some('b')) if base != Base::Hex => Some(2),
        _ => None,
    };
    let radix = prefixed.unwrap_or_else(|| base.radix());
    let start = if prefixed.is_some() { i + 2 } else { i };
    let mut end = start;
    let mut value = Some(0u64);
    while let Some(c) = chars.get(end) {
        if keyword_at(chars, end).is_some() {
            break;
        }
        let Some(digit) = c.to_digit(radix) else {
            break;
        };
        value = value
            .and_then(|v| v.checked_mul(radix.into()))
            .and_then(|v| v.checked_add(digit.into()));
        end += 1;
    }
    if end == start {
        return Err(if end == chars.len() {
            CalcError::Incomplete
        } else {
            CalcError::Syntax
        });
    }
    // "0b12" is a mistake, not "0b1" followed by "2".
    let glued = chars.get(end).is_some_and(char::is_ascii_alphanumeric)
        && keyword_at(chars, end).is_none()
        && !partial_keyword(chars, end);
    if glued {
        return Err(CalcError::Syntax);
    }
    Ok((Token::Num(value), end))
}

fn tokenize(src: &str, base: Base) -> Result<Vec<Spanned>, CalcError> {
    let chars: Vec<char> = src.chars().collect();
    let mut tokens: Vec<Spanned> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let (token, end) = if c.is_whitespace() {
            i += 1;
            continue;
        } else if let Some(word) = keyword_at(&chars, i) {
            let token = match word {
                "and" => Token::And,
                "or" => Token::Or,
                "xor" => Token::Xor,
                "not" => Token::Not,
                "mod" => Token::Mod,
                _ => Token::Ans,
            };
            (token, i + word.len())
        } else if c.is_ascii_digit() || c.is_digit(base.radix()) {
            number(&chars, i, base)?
        } else if c == '\'' {
            match (chars.get(i + 1), chars.get(i + 2)) {
                (Some(&inner), Some('\'')) => (Token::Char(inner), i + 3),
                (None, _) | (Some(_), None) => return Err(CalcError::Incomplete),
                _ => return Err(CalcError::Syntax),
            }
        } else if c == '<' || c == '>' {
            match chars.get(i + 1) {
                Some(&next) if next == c && c == '<' => (Token::ShiftLeft, i + 2),
                Some(&next) if next == c => (Token::ShiftRight, i + 2),
                None => return Err(CalcError::Incomplete),
                _ => return Err(CalcError::Syntax),
            }
        } else {
            let token = match c {
                '+' => Token::Plus,
                '-' | '−' => Token::Minus,
                '*' | '×' => Token::Star,
                '/' | '÷' => Token::Slash,
                '&' => Token::And,
                '|' => Token::Or,
                '~' => Token::Not,
                '(' => Token::Open,
                ')' => Token::Close,
                _ if c.is_alphabetic() && partial_keyword(&chars, i) => {
                    return Err(CalcError::Incomplete);
                }
                _ => return Err(CalcError::Syntax),
            };
            (token, i + 1)
        };
        tokens.push((token, i, end));
        if tokens.len() > MAX_TOKENS {
            return Err(CalcError::TooLarge);
        }
        i = end;
    }
    Ok(tokens)
}

/// Binding strength of a binary operator.
fn level(token: Token) -> Option<u8> {
    Some(match token {
        Token::Or => 1,
        Token::Xor => 2,
        Token::And => 3,
        Token::ShiftLeft | Token::ShiftRight => 4,
        Token::Plus | Token::Minus => 5,
        Token::Star | Token::Slash | Token::Mod => 6,
        _ => return None,
    })
}

/// Parses and evaluates in one pass.
struct Machine {
    tokens: Vec<Spanned>,
    pos: usize,
    depth: usize,
    word: Word,
    ans: Option<u64>,
}

impl Machine {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).map(|t| t.0)
    }

    fn error_here(&self) -> CalcError {
        if self.pos < self.tokens.len() {
            CalcError::Syntax
        } else {
            CalcError::Incomplete
        }
    }

    fn apply(&self, op: Token, a: u64, b: u64) -> Result<u64, CalcError> {
        let word = self.word;
        let divide = |signed: fn(i64, i64) -> i64, unsigned: fn(u64, u64) -> u64| {
            if b == 0 {
                Err(CalcError::DivisionByZero)
            } else if word.signed {
                Ok(signed(word.extend(a), word.extend(b)) as u64)
            } else {
                Ok(unsigned(a, b))
            }
        };
        let value = match op {
            Token::Or => a | b,
            Token::Xor => a ^ b,
            Token::And => a & b,
            Token::Plus => a.wrapping_add(b),
            Token::Minus => a.wrapping_sub(b),
            Token::Star => a.wrapping_mul(b),
            Token::Slash => divide(i64::wrapping_div, |a, b| a / b)?,
            Token::Mod => divide(i64::wrapping_rem, |a, b| a % b)?,
            Token::ShiftLeft | Token::ShiftRight => {
                if word.is_negative(b) {
                    return Err(CalcError::Domain);
                }
                let amount = u32::try_from(b).ok().filter(|&n| n < word.bits.into());
                match (op, amount) {
                    (Token::ShiftLeft, Some(n)) => a << n,
                    (Token::ShiftLeft, None) => 0,
                    (_, Some(n)) => (word.extend(a) >> n) as u64 & word.mask(),
                    (_, None) if word.is_negative(a) => u64::MAX,
                    (_, None) => 0,
                }
            }
            _ => return Err(self.error_here()),
        };
        Ok(value & word.mask())
    }

    fn binary(&mut self, minimum: u8) -> Result<u64, CalcError> {
        let mut value = self.unary()?;
        while let Some(op) = self.peek() {
            let Some(strength) = level(op).filter(|&l| l >= minimum) else {
                break;
            };
            self.pos += 1;
            let rhs = self.binary(strength + 1)?;
            value = self.apply(op, value, rhs)?;
        }
        Ok(value)
    }

    /// Every recursion passes through here, so this bounds the stack.
    fn unary(&mut self) -> Result<u64, CalcError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(CalcError::TooLarge);
        }
        let token = self.peek().ok_or(CalcError::Incomplete)?;
        let mask = self.word.mask();
        let fits = |v: u64| {
            if v <= mask {
                Ok(v)
            } else {
                Err(CalcError::TooLarge)
            }
        };
        let start = self.pos;
        self.pos += 1;
        let value = match token {
            Token::Num(v) => fits(v.ok_or(CalcError::TooLarge)?)?,
            Token::Char(c) => fits(u64::from(u32::from(c)))?,
            Token::Ans => {
                self.ans
                    .ok_or_else(|| CalcError::UnknownName("ans".into()))?
                    & mask
            }
            Token::Minus => self.unary()?.wrapping_neg() & mask,
            Token::Plus => self.unary()?,
            Token::Not => !self.unary()? & mask,
            Token::Open => {
                let inner = self.binary(1)?;
                if self.peek() != Some(Token::Close) {
                    return Err(self.error_here());
                }
                self.pos += 1;
                inner
            }
            _ => {
                self.pos = start;
                return Err(self.error_here());
            }
        };
        self.depth -= 1;
        Ok(value)
    }
}

/// The bit pattern of `src`, reading unprefixed numbers in `base`.
pub fn evaluate(src: &str, base: Base, word: Word, ans: Option<u64>) -> Result<u64, CalcError> {
    let result = evaluate_all(src, base, word, ans);
    if result != Err(CalcError::Syntax) {
        return result;
    }
    // In hexadecimal "5 a" may be "5 and" being typed: "a" is also a digit.
    let head = src.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let tail = src[head.len()..].to_ascii_lowercase();
    let typing = !tail.is_empty() && KEYWORDS.iter().any(|k| k.starts_with(&tail) && *k != tail);
    if typing && evaluate_all(head, base, word, ans) != Err(CalcError::Syntax) {
        return Err(CalcError::Incomplete);
    }
    result
}

fn evaluate_all(src: &str, base: Base, word: Word, ans: Option<u64>) -> Result<u64, CalcError> {
    let tokens = tokenize(src, base)?;
    if tokens.is_empty() {
        return Err(CalcError::Empty);
    }
    let mut machine = Machine {
        tokens,
        pos: 0,
        depth: 0,
        word,
        ans,
    };
    let value = machine.binary(1)?;
    if machine.pos < machine.tokens.len() {
        return Err(machine.error_here());
    }
    Ok(value)
}

/// The value written in `base`, without prefix. Only decimal shows a sign.
pub fn render(value: u64, base: Base, word: Word) -> String {
    let value = value & word.mask();
    match base {
        Base::Bin => format!("{value:b}"),
        Base::Oct => format!("{value:o}"),
        Base::Hex => format!("{value:X}"),
        Base::Dec if word.signed => word.extend(value).to_string(),
        Base::Dec => value.to_string(),
    }
}

/// A number on its own, possibly negated.
fn is_lone(tokens: &[Spanned]) -> bool {
    matches!(
        tokens,
        [(Token::Num(_), ..)] | [(Token::Minus, ..), (Token::Num(_), ..)]
    )
}

/// True when `src` is a value rather than a calculation.
pub fn is_lone_value(src: &str, base: Base) -> bool {
    tokenize(src, base).is_ok_and(|tokens| is_lone(&tokens))
}

/// Rewrites `src` from one base to another, keeping every number's value.
/// Half-typed input is converted as far as it goes.
pub fn convert(src: &str, from: Base, to: Base, word: Word) -> Result<String, CalcError> {
    if src.trim().is_empty() {
        return Ok(src.into());
    }
    let chars: Vec<char> = src.chars().collect();
    let tokens = tokenize(src, from)?;
    // A lone value, as left by "=", is shown the way the new base shows it.
    if is_lone(&tokens)
        && let Ok(value) = evaluate(src, from, word, None)
    {
        return Ok(render(value, to, word));
    }
    let wide = Word {
        bits: 64,
        signed: false,
    };
    let mut out = String::new();
    let mut copied = 0;
    for (token, start, end) in tokens {
        if let Token::Num(value) = token {
            out.extend(&chars[copied..start]);
            out += &render(value.ok_or(CalcError::TooLarge)?, to, wide);
            copied = end;
        }
    }
    out.extend(&chars[copied..]);
    Ok(out)
}

pub fn toggle_bit(value: u64, bit: u8, word: Word) -> u64 {
    if bit < word.bits {
        value ^ (1 << bit)
    } else {
        value
    }
}

/// The printable character with this code, if there is one. Private use
/// codes have no shape of their own, so they have none.
pub fn as_char(value: u64) -> Option<char> {
    let private = |c: char| matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}');
    u32::try_from(value)
        .ok()
        .and_then(char::from_u32)
        .filter(|&c| !c.is_control() && !private(c))
}
