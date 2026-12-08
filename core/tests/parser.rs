use atolcalc_core::{BinOp, CalcError, Expr, Stmt, parse};

fn op(s: &str) -> BinOp {
    match parse(s) {
        Ok(Stmt::Expr(Expr::Binary(op, _, _))) => op,
        other => panic!("{s}: {other:?}"),
    }
}

#[test]
fn precedence() {
    assert_eq!(parse("-2^2"), parse("-(2^2)"));
    assert_eq!(parse("2^3^2"), parse("2^(3^2)"));
    assert_eq!(parse("1+2*3"), parse("1+(2*3)"));
}

#[test]
fn implicit_multiplication() {
    assert_eq!(parse("2pi"), parse("2*pi"));
    assert_eq!(parse("3(4+1)"), parse("3*(4+1)"));
    assert!(parse("2 3").is_err());
}

#[test]
fn calls_and_assignment() {
    assert!(matches!(parse("root(8;3)"), Ok(Stmt::Expr(Expr::Call(_, a))) if a.len() == 2));
    assert!(matches!(parse("r = 2+1"), Ok(Stmt::Assign(n, _)) if n == "r"));
}

#[test]
fn incomplete_is_not_syntax_error() {
    for s in ["12*", "(3+4", "sqrt("] {
        assert_eq!(parse(s), Err(CalcError::Incomplete), "{s}");
    }
    assert_eq!(parse("  "), Err(CalcError::Empty));
}

#[test]
fn deep_nesting_and_long_input() {
    assert!(parse(&"(".repeat(100_000)).is_err());
    assert!(parse(&"-".repeat(100_000)).is_err());
    assert!(parse(&"(".repeat(900)).is_err());
}

#[test]
fn relative_percent() {
    assert_eq!(op("200+10%"), BinOp::AddPct);
    assert_eq!(op("200-10%"), BinOp::SubPct);
    assert_eq!(op("200+-10%"), BinOp::AddPct);
    assert_eq!(op("200+(10%)"), BinOp::Add);
    assert_eq!(op("200+10%*2"), BinOp::Add);
    assert_eq!(op("200*10%"), BinOp::Mul);
}
