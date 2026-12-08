mod common;

use atolcalc_core::{AngleUnit, CalcError};
use common::{err, eval_in, run};

fn deg(s: &str) -> String {
    eval_in(AngleUnit::Degrees, s).unwrap_or_else(|e| panic!("{s}: {e:?}"))
}

#[test]
fn residue_snaps_to_zero() {
    assert_eq!(run("sin(pi)"), "0");
    assert_eq!(deg("cos(90)"), "0");
    assert_eq!(deg("sin(360000)"), "0");
    assert_eq!(
        eval_in(AngleUnit::Degrees, "tan(90)"),
        Err(CalcError::Domain)
    );
}

#[test]
fn angle_units() {
    assert_eq!(deg("sin(30)"), "0.5");
    assert_eq!(deg("asin(0.5)"), "30");
    assert_eq!(deg("acos(0)"), "90");
    assert_eq!(deg("atan(1)"), "45");
    assert_eq!(deg("tan(45)"), "1");
    assert_eq!(eval_in(AngleUnit::Gradians, "sin(100)").unwrap(), "1");
    assert_eq!(deg("sinh(0)"), "0");
}

#[test]
fn logs_and_roots() {
    assert_eq!(run("log(1000)"), "3");
    assert_eq!(run("log2(8)"), "3");
    assert_eq!(run("ln(e^2)"), "2");
    assert_eq!(run("logb(8;2)"), "3");
    assert_eq!(run("exp(0)"), "1");
    assert_eq!(run("sqrt(2)^2"), "2");
    assert_eq!(run("cbrt(-8)"), "-2");
    assert_eq!(run("root(-32;5)"), "-2");
    assert_eq!(run("√16"), "4");
    assert_eq!(run("SQRT(9)"), "3");
}

#[test]
fn rounding_functions() {
    assert_eq!(run("abs(-3)"), "3");
    assert_eq!(run("round(2.5)"), "3");
    assert_eq!(run("round(-2.5)"), "-3");
    assert_eq!(run("floor(-1.5)"), "-2");
    assert_eq!(run("ceil(1.2)"), "2");
    assert_eq!(run("floor((0.1+0.2)*10)"), "3");
}

#[test]
fn constants() {
    assert_eq!(run("pi"), "3.14159265359");
    assert_eq!(run("tau/2-pi"), "0");
    assert_eq!(run("phi^2-phi-1"), "0");
    assert_eq!(run("c"), "299792458");
    assert_eq!(run("h"), "6.62607015e-34");
    assert_eq!(run("NA*kB-R"), "0");
}

#[test]
fn domains() {
    for s in [
        "sqrt(-1)",
        "ln(0)",
        "log(-1)",
        "asin(2)",
        "root(-16;4)",
        "acosh(0)",
        "atanh(1)",
        "logb(2;1)",
        "root(2;0)",
    ] {
        assert_eq!(err(s), CalcError::Domain, "{s}");
    }
}

#[test]
fn huge_arguments() {
    for s in ["exp(1e9)", "sinh(1e9)", "sin(1e100)"] {
        assert_eq!(err(s), CalcError::TooLarge, "{s}");
    }
}

#[test]
fn wrong_arity() {
    assert!(matches!(err("sqrt(1;2)"), CalcError::Syntax));
    assert!(matches!(err("logb(1)"), CalcError::Syntax));
}

#[test]
fn residue_with_negative_arguments() {
    assert_eq!(deg("sin(-180e20)"), "0");
    assert_eq!(run("sin(-1e20*pi)"), "0");
    assert_eq!(
        eval_in(AngleUnit::Degrees, "tan(-90-180e20)"),
        Err(CalcError::Domain)
    );
    assert_eq!(err("atanh(-1)"), CalcError::Domain);
    assert_eq!(run("2^-200000"), "0");
    assert_eq!(err("exp(1e9)"), CalcError::TooLarge);
    assert_eq!(run("exp(-1e9)"), "0");
}

#[test]
fn remainder_of_large_numbers_is_exact() {
    assert_eq!(run("2e61 mod 3"), "2");
    assert_eq!(run("-2e61 mod 3"), "-2");
    assert_eq!(run("1e100 mod 7"), "4");
    assert_eq!(run("2^200 mod 10"), "6");
    assert_eq!(run("5.5 mod 2"), "1.5");
    assert_eq!(run("3 mod -2"), "1");
    assert_eq!(run("-3 mod 2"), "-1");
    assert_eq!(run("1 mod 0.1"), "0");
    assert_eq!(run("0.3 mod 0.1"), "0");
    assert_eq!(err("1 mod 0"), CalcError::DivisionByZero);
}

#[test]
fn exact_sums_of_long_numbers_keep_their_digits() {
    assert_eq!(run("1e61+1-1e61"), "1");
    assert_eq!(run("10^70+1-10^70"), "1");
    assert_eq!(run("0.1+0.2-0.3"), "0");
}

#[test]
fn tiny_angles_are_not_residue() {
    assert_eq!(run("sin(1e-70)"), "1e-70");
    assert_eq!(run("tan(1e-70)"), "1e-70");
    assert_eq!(deg("sin(1e-70)"), "1.74532925199e-72");
    assert_eq!(deg("sin(180*1e30)"), "0");
}

#[test]
fn large_factorial_results_can_be_typed_back() {
    assert_eq!(run("10000!"), "2.84625968092e35659");
    assert_eq!(run("2.84625968092e35659"), "2.84625968092e35659");
}
