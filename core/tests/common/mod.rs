#![allow(dead_code)]

use atolcalc_core::{AngleUnit, CalcError, Engine, Env, FormatOptions, Stmt, parse};
use std::collections::BTreeMap;

pub fn eval_in(angle: AngleUnit, src: &str) -> Result<String, CalcError> {
    let Stmt::Expr(expr) = parse(src)? else {
        panic!("assignment in {src}")
    };
    let vars = BTreeMap::new();
    let mut engine = Engine::new();
    let value = engine.eval(
        &expr,
        &Env {
            angle,
            vars: &vars,
            pins: &vars,
        },
    )?;
    Ok(engine.format(&value, &FormatOptions::default()))
}

pub fn run(src: &str) -> String {
    eval_in(AngleUnit::Radians, src).unwrap_or_else(|e| panic!("{src}: {e:?}"))
}

pub fn err(src: &str) -> CalcError {
    eval_in(AngleUnit::Radians, src).expect_err(src)
}
