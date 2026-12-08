use crate::CalcError;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(String),
    Name(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Percent,
    Bang,
    LParen,
    RParen,
    Semi,
    Equals,
    Sqrt,
}

/// Splits `src` into tokens.
pub fn tokenize(src: &str) -> Result<Vec<Token>, CalcError> {
    let chars: Vec<char> = src.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || is_point(c) {
            let (text, end) = number(&chars, i)?;
            // "0x10" is a based literal, not 0 times 10: refuse it here.
            let prefix = text == "0"
                && matches!(chars.get(end), Some('x' | 'b' | 'o'))
                && chars.get(end + 1).is_some_and(char::is_ascii_alphanumeric);
            if prefix {
                return Err(CalcError::Syntax);
            }
            tokens.push(Token::Num(text));
            i = end;
        } else if c.is_ascii_alphabetic() {
            let mut end = i + 1;
            while end < chars.len() && chars[end].is_ascii_alphanumeric() {
                end += 1;
            }
            // After a value, a lone "x" is multiplication, also when glued to
            // a number: 2x3. Elsewhere it is a name, so "x = 5" works.
            let after_value = matches!(
                tokens.last(),
                Some(Token::Num(_) | Token::Name(_) | Token::RParen | Token::Percent | Token::Bang)
            );
            if c == 'x' && after_value && (end == i + 1 || chars[i + 1].is_ascii_digit()) {
                tokens.push(Token::Star);
                i += 1;
            } else {
                tokens.push(Token::Name(chars[i..end].iter().collect()));
                i = end;
            }
        } else {
            let token = match c {
                '+' => Token::Plus,
                '-' | '−' => Token::Minus,
                '*' | '×' => Token::Star,
                '/' | '÷' => Token::Slash,
                '^' => Token::Caret,
                '%' => Token::Percent,
                '!' => Token::Bang,
                '(' => Token::LParen,
                ')' => Token::RParen,
                ';' => Token::Semi,
                '=' => Token::Equals,
                '√' => Token::Sqrt,
                _ => return Err(CalcError::Syntax),
            };
            tokens.push(token);
            i += 1;
        }
    }
    Ok(tokens)
}

fn is_point(c: char) -> bool {
    c == '.' || c == ','
}

fn digits(chars: &[char], mut i: usize, out: &mut String) -> usize {
    while i < chars.len() && chars[i].is_ascii_digit() {
        out.push(chars[i]);
        i += 1;
    }
    i
}

/// Reads a number starting at `start`; returns it with "." as the decimal
/// point, and the index after it.
fn number(chars: &[char], start: usize) -> Result<(String, usize), CalcError> {
    let mut text = String::new();
    let mut i = digits(chars, start, &mut text);
    if i < chars.len() && is_point(chars[i]) {
        text.push('.');
        i = digits(chars, i + 1, &mut text);
    }
    if text == "." {
        return Err(CalcError::Syntax);
    }
    // "2e3" is an exponent; "2e" is 2 times the constant e.
    if i < chars.len() && matches!(chars[i], 'e' | 'E') {
        let sign = matches!(chars.get(i + 1), Some('+' | '-'));
        let first = i + 1 + usize::from(sign);
        if chars.get(first).is_some_and(char::is_ascii_digit) {
            text.push('e');
            if sign {
                text.push(chars[i + 1]);
            }
            i = digits(chars, first, &mut text);
        }
    }
    // A second decimal point, as in "1.234,56", is never guessed at.
    if i < chars.len() && is_point(chars[i]) {
        return Err(CalcError::Syntax);
    }
    Ok((text, i))
}
