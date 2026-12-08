use atolcalc_core::{CalcError, Session};

#[test]
fn ans_and_variables() {
    let mut s = Session::new();
    assert_eq!(s.commit("2+3").unwrap(), "5");
    assert_eq!(s.commit("r = ans*2").unwrap(), "10");
    assert_eq!(s.preview("r+1").unwrap(), "11");
}

#[test]
fn preview_has_no_effect() {
    let mut s = Session::new();
    s.preview("a = 1").unwrap();
    assert_eq!(s.preview("a"), Err(CalcError::UnknownName("a".into())));
}

#[test]
fn reserved_names() {
    let mut s = Session::new();
    for n in ["pi", "sin", "ans", "mod"] {
        assert_eq!(
            s.commit(&format!("{n} = 1")),
            Err(CalcError::ReservedName(n.into()))
        );
    }
}

#[test]
fn memory() {
    let mut s = Session::new();
    s.memory_add("10").unwrap();
    s.memory_sub("3").unwrap();
    assert_eq!(s.memory_recall(), Some("7".into()));
    s.memory_clear();
    assert_eq!(s.memory_recall(), None);
}

#[test]
fn chaining_on_a_result_keeps_full_precision() {
    let mut s = Session::new();
    assert_eq!(s.commit("1/3").unwrap(), "0.333333333333");
    assert_eq!(s.preview("0.333333333333*3").unwrap(), "1");
    // A longer number that merely starts the same is taken literally.
    assert_eq!(s.preview("0.3333333333339*1").unwrap(), "0.333333333334");
}

#[test]
fn chaining_percent_on_a_result() {
    let mut s = Session::new();
    assert_eq!(s.commit("200+10%").unwrap(), "220");
    assert_eq!(s.commit("220+10%").unwrap(), "242");
}

#[test]
fn negative_result_followed_by_power_reads_as_typed() {
    let mut s = Session::new();
    s.commit("0-8").unwrap();
    assert_eq!(s.preview("-8^2").unwrap(), "-64");
}

#[test]
fn x_is_a_name_where_no_value_precedes_it() {
    let mut s = Session::new();
    assert_eq!(s.commit("x = 5").unwrap(), "5");
    assert_eq!(s.commit("x2 = 2").unwrap(), "2");
    assert_eq!(s.preview("x x2").unwrap(), "10");
    assert_eq!(s.preview("2x3").unwrap(), "6");
    assert_eq!(s.preview("(x+1)x2").unwrap(), "12");
}

#[test]
fn recalled_memory_keeps_its_full_value() {
    let mut s = Session::new();
    s.memory_add("1/3").unwrap();
    let recalled = s.memory_recall().unwrap();
    assert_eq!(recalled, "0.333333333333");
    assert_eq!(s.preview(&format!("{recalled}*3")).unwrap(), "1");
    assert_eq!(s.preview(&format!("-{recalled}*3")).unwrap(), "-1");
}

#[test]
fn pinned_text_stands_for_the_full_value() {
    let mut s = Session::new();
    s.commit("2/3").unwrap();
    let full = s.full_result().unwrap();
    let value = s.value(&full).unwrap();
    s.pin("0,666666666667", value);
    assert_eq!(s.preview("0,666666666667*3").unwrap(), "2");
    assert_eq!(
        s.preview("0,666666666667*3").unwrap(),
        s.preview("2/3*3").unwrap()
    );
}
