use atolcalc_core::CalcError;
use atolcalc_core::programmer::{Base, Word, as_char, convert, evaluate, render, toggle_bit};

const U8: Word = Word {
    bits: 8,
    signed: false,
};
const S8: Word = Word {
    bits: 8,
    signed: true,
};
const U64: Word = Word {
    bits: 64,
    signed: false,
};

fn dec(src: &str, word: Word) -> String {
    let value = evaluate(src, Base::Dec, word, None).unwrap_or_else(|e| panic!("{src}: {e:?}"));
    render(value, Base::Dec, word)
}

fn eval(src: &str, base: Base, word: Word) -> Result<u64, CalcError> {
    evaluate(src, base, word, None)
}

fn is_syntax(r: Result<u64, CalcError>) -> bool {
    matches!(r, Err(CalcError::Syntax))
}

#[test]
fn literals_and_bases() {
    assert_eq!(eval("FF", Base::Hex, U8), Ok(255));
    assert_eq!(eval("ff", Base::Hex, U8), Ok(255));
    assert_eq!(eval("0b1", Base::Hex, U64), Ok(0xB1));
    assert_eq!(eval("0x10+0o10+0b10", Base::Dec, U64), Ok(26));
    assert_eq!(eval("'A'+1", Base::Dec, U8), Ok(66));
    assert_eq!(dec("0xFF", S8), "-1");
    assert_eq!(eval("256", Base::Dec, U8), Err(CalcError::TooLarge));
    assert_eq!(
        eval("99999999999999999999999", Base::Dec, U64),
        Err(CalcError::TooLarge)
    );
    assert!(is_syntax(eval("12", Base::Bin, U8)));
}

#[test]
fn bit_operations() {
    assert_eq!(dec("12 and 10", U8), "8");
    assert_eq!(dec("12 | 3", U8), "15");
    assert_eq!(dec("12 xor 10", U8), "6");
    assert_eq!(dec("12XOR10", U8), "6");
    assert_eq!(dec("not 0", U8), "255");
    assert_eq!(dec("~0", S8), "-1");
    assert_eq!(dec("1<<7", S8), "-128");
    assert_eq!(dec("-128>>7", S8), "-1");
    assert_eq!(dec("128>>7", U8), "1");
    assert_eq!(dec("1>>8", U8), "0");
    assert_eq!(dec("-1>>64", S8), "-1");
    assert_eq!(dec("1 or 2 and 3 << 1", U8), "3");
    assert_eq!(eval("Aand6", Base::Hex, U8), Ok(2));
}

#[test]
fn overflow_wraps_at_every_width() {
    for (bits, max, min) in [
        (8, "127", "-128"),
        (16, "32767", "-32768"),
        (32, "2147483647", "-2147483648"),
        (64, "9223372036854775807", "-9223372036854775808"),
    ] {
        let word = Word { bits, signed: true };
        assert_eq!(dec(&format!("{max}+1"), word), min, "{bits}");
        assert_eq!(dec(&format!("-{max}-2"), word), max, "{bits}");
        assert_eq!(dec(&format!("({max}+1)/-1"), word), min, "{bits}");
        assert_eq!(dec(&format!("({max}+1) mod -1"), word), "0", "{bits}");
    }
    assert_eq!(dec("0-1", U8), "255");
    assert_eq!(dec("16*16", U8), "0");
    assert_eq!(dec("18446744073709551615*18446744073709551615", U64), "1");
}

#[test]
fn division_and_errors() {
    assert_eq!(dec("-7/2", S8), "-3");
    assert_eq!(dec("-7 mod 2", S8), "-1");
    assert_eq!(dec("2×3−8÷4", S8), "4");
    assert_eq!(eval("1/0", Base::Dec, S8), Err(CalcError::DivisionByZero));
    assert_eq!(
        eval("1 mod 0", Base::Dec, S8),
        Err(CalcError::DivisionByZero)
    );
    assert_eq!(eval("1<<-1", Base::Dec, S8), Err(CalcError::Domain));
    for s in ["1^2", "50%", "1.5", "1,5", "2 3", "zz"] {
        assert!(is_syntax(eval(s, Base::Dec, S8)), "{s}");
    }
    for s in ["12 and", "12 an", "(1", "1<", "0x", "'", "'A", "not"] {
        assert_eq!(eval(s, Base::Dec, S8), Err(CalcError::Incomplete), "{s}");
    }
    assert_eq!(eval("  ", Base::Dec, S8), Err(CalcError::Empty));
}

#[test]
fn hostile_input() {
    assert_eq!(dec("1<<1000000", U64), "0");
    for s in ["(".repeat(100_000), "~".repeat(100_000), "-".repeat(900)] {
        assert_eq!(eval(&s, Base::Dec, U64), Err(CalcError::TooLarge));
    }
}

#[test]
fn ans_is_cut_to_the_word() {
    assert_eq!(evaluate("ans", Base::Dec, U8, Some(300)), Ok(44));
    assert_eq!(
        evaluate("ans", Base::Dec, U8, None),
        Err(CalcError::UnknownName("ans".into()))
    );
}

#[test]
fn rendering() {
    assert_eq!(render(255, Base::Hex, U8), "FF");
    assert_eq!(render(255, Base::Oct, S8), "377");
    assert_eq!(render(255, Base::Bin, S8), "11111111");
    assert_eq!(render(255, Base::Dec, S8), "-1");
    assert_eq!(render(255, Base::Dec, U8), "255");
}

#[test]
fn base_change_keeps_values() {
    let to = |s, from, to| convert(s, from, to, U8).unwrap();
    assert_eq!(to("10+(5 and 3)", Base::Dec, Base::Hex), "A+(5 and 3)");
    assert_eq!(to("FF xor ans", Base::Hex, Base::Dec), "255 xor ans");
    assert_eq!(to("12 and", Base::Dec, Base::Bin), "1100 and");
    assert_eq!(to("0x1F + 'A'", Base::Dec, Base::Oct), "37 + 'A'");
    assert_eq!(to("", Base::Dec, Base::Hex), "");
    // A value too large for the word is still the same value.
    assert_eq!(to("300", Base::Dec, Base::Hex), "12C");
}

#[test]
fn base_change_of_a_lone_value_shows_its_bits() {
    assert_eq!(convert("-128", Base::Dec, Base::Hex, S8).unwrap(), "80");
    assert_eq!(convert("80", Base::Hex, Base::Dec, S8).unwrap(), "-128");
}

#[test]
fn base_change_refuses_what_it_cannot_read() {
    for s in ["12", "1.5"] {
        assert!(convert(s, Base::Bin, Base::Dec, U8).is_err(), "{s}");
    }
    assert!(convert("99999999999999999999", Base::Dec, Base::Hex, U64).is_err());
}

#[test]
fn bits_and_chars() {
    assert_eq!(toggle_bit(0, 7, S8), 128);
    assert_eq!(toggle_bit(128, 7, S8), 0);
    assert_eq!(toggle_bit(1, 9, S8), 1);
    assert_eq!(toggle_bit(0, 63, U64), 1 << 63);
    assert_eq!(as_char(65), Some('A'));
    assert_eq!(as_char(10), None);
    assert_eq!(as_char(0xD800), None);
    assert_eq!(as_char(u64::MAX), None);
    assert_eq!(as_char(0xF00F), None);
    assert_eq!(as_char(0x4E2D), Some('中'));
}

#[test]
fn digits_outside_the_prefix_base_are_an_error() {
    for s in ["0b12", "0o19", "0b1F"] {
        assert!(is_syntax(eval(s, Base::Dec, U64)), "{s}");
        assert!(convert(s, Base::Dec, Base::Hex, U64).is_err(), "{s}");
    }
    assert_eq!(eval("12an", Base::Dec, U64), Err(CalcError::Incomplete));
    assert_eq!(eval("12and4", Base::Dec, U64), Ok(4));
}

#[test]
fn keyword_being_typed_in_hex_is_incomplete() {
    let u16 = Word {
        bits: 16,
        signed: false,
    };
    assert_eq!(eval("5 a", Base::Hex, u16), Err(CalcError::Incomplete));
    assert_eq!(eval("(5)a", Base::Hex, u16), Err(CalcError::Incomplete));
    assert_eq!(eval("5 an", Base::Hex, u16), Err(CalcError::Incomplete));
    assert_eq!(eval("5 and 4", Base::Hex, u16), Ok(4));
    assert_eq!(eval("5A", Base::Hex, u16), Ok(0x5A));
    assert!(is_syntax(eval("5 ad", Base::Hex, u16)));
}
