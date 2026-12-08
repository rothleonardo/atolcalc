mod common;

use atolcalc_core::CalcError;
use common::{err, run};

#[test]
fn exact_decimals() {
    assert_eq!(run("0.1+0.2"), "0.3");
    assert_eq!(run("1/3*3"), "1");
    assert_eq!(run("0.1+0.2-0.3"), "0");
}

#[test]
fn operations() {
    assert_eq!(run("50%"), "0.5");
    assert_eq!(run("15%*80"), "12");
    assert_eq!(run("7 mod 3"), "1");
    assert_eq!(run("1 mod 0.1"), "0");
    assert_eq!(run("-7 mod 3"), "-1");
    assert_eq!(run("5!"), "120");
    assert_eq!(run("0!"), "1");
    assert_eq!(run("2^-1"), "0.5");
    assert_eq!(run("(-2)^3"), "-8");
}

#[test]
fn percent() {
    for (e, r) in [
        ("200+10%", "220"),
        ("200+5%", "210"),
        ("150+20%", "180"),
        ("200-10%", "180"),
        ("500-20%", "400"),
        ("150-5%", "142.5"),
        ("200*10%", "20"),
        ("150*50%", "75"),
        ("80*25%", "20"),
        ("200/10%", "2000"),
        ("100/50%", "200"),
        ("80/25%", "320"),
        ("10%", "0.1"),
        ("50%", "0.5"),
        ("125%", "1.25"),
        ("200+10%*2", "200.2"),
        ("200*10%+5", "25"),
        ("200+10%+10%", "242"),
        ("200+(10%)", "200.1"),
        ("200+-10%", "180"),
        ("200--10%", "220"),
        ("-200+10%", "-220"),
        ("10%+10%", "0.11"),
        ("0.1+10%", "0.11"),
        ("99.9-0.1%", "99.8001"),
        ("200+2.5%", "205"),
        ("(100+100)+10%", "220"),
        ("200+(2+3)%", "210"),
    ] {
        assert_eq!(run(e), r, "{e}");
    }
    assert_eq!(err("5/0%"), CalcError::DivisionByZero);
}

#[test]
fn errors() {
    assert_eq!(err("1/0"), CalcError::DivisionByZero);
    assert_eq!(err("5 mod 0"), CalcError::DivisionByZero);
    assert_eq!(err("0^-1"), CalcError::DivisionByZero);
    assert_eq!(err("2.5!"), CalcError::Domain);
    assert_eq!(err("(-1)!"), CalcError::Domain);
    assert_eq!(err("(-8)^(1/3)"), CalcError::Domain);
    assert_eq!(err("zz+1"), CalcError::UnknownName("zz".into()));
}

#[test]
fn huge_input_fails_fast() {
    for s in ["9^9^9", "100000!", "1e999999999", "1e-999999999"] {
        assert_eq!(err(s), CalcError::TooLarge, "{s}");
    }
}

#[test]
fn notation() {
    assert_eq!(run("1e20"), "1e20");
    assert_eq!(run("2^40"), "1099511627776");
    assert_eq!(run("1/1e15"), "1e-15");
    assert_eq!(run("-1.5e-12"), "-1.5e-12");
    assert_eq!(run("2/3"), "0.666666666667");
    assert_eq!(run("0.00012"), "0.00012");
}
