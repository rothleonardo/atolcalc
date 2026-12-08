use atolcalc_core::{CalcError, Token, tokenize};

fn kinds(s: &str) -> Vec<Token> {
    tokenize(s).unwrap()
}
fn num(s: &str) -> Token {
    Token::Num(s.into())
}

#[test]
fn decimal_comma_and_dot() {
    assert_eq!(kinds("0,1+.2"), [num("0.1"), Token::Plus, num(".2")]);
}

#[test]
fn operator_aliases() {
    assert_eq!(kinds("2×3÷4−1"), kinds("2*3/4-1"));
    assert_eq!(kinds("2x3"), kinds("2*3"));
    assert_eq!(kinds("exp"), [Token::Name("exp".into())]);
}

#[test]
fn exponent_versus_constant_e() {
    assert_eq!(kinds("2e3"), [num("2e3")]);
    assert_eq!(kinds("2e"), [num("2"), Token::Name("e".into())]);
}

#[test]
fn thousands_separator_is_rejected() {
    assert!(matches!(tokenize("1.234,56"), Err(CalcError::Syntax)));
}

#[test]
fn unknown_char() {
    assert_eq!(tokenize("2$"), Err(CalcError::Syntax));
}

#[test]
fn based_literals_are_not_multiplication() {
    for s in ["0x10", "0x1F", "0b11", "0o7"] {
        assert!(matches!(tokenize(s), Err(CalcError::Syntax)), "{s}");
    }
    assert_eq!(kinds("10x3"), kinds("10*3"));
}
