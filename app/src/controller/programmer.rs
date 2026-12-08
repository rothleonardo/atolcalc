//! Programmer mode: integers in a chosen base and word size.

use super::Controller;
use crate::storage::{Entry, Mode};
use atolcalc_core::CalcError;
use atolcalc_core::programmer::{
    Base, Word, as_char, convert, evaluate, is_lone_value, render, toggle_bit,
};

/// What the programmer display shows.
pub struct ProgView {
    /// HEX, DEC, OCT and BIN; empty while there is no value.
    pub rows: [String; 4],
    pub value: u64,
    pub character: Option<char>,
    pub error: Option<CalcError>,
}

pub const ROWS: [Base; 4] = [Base::Hex, Base::Dec, Base::Oct, Base::Bin];

fn base_of(radix: u8) -> Base {
    match radix {
        2 => Base::Bin,
        8 => Base::Oct,
        16 => Base::Hex,
        _ => Base::Dec,
    }
}

fn blank(error: Option<CalcError>) -> ProgView {
    ProgView {
        rows: Default::default(),
        value: 0,
        character: None,
        error,
    }
}

impl Controller {
    pub fn base(&self) -> Base {
        base_of(self.settings.base)
    }

    pub fn word(&self) -> Word {
        Word {
            bits: self.settings.word_bits,
            signed: self.settings.signed,
        }
    }

    fn evaluate_integer(&self, expr: &str) -> Result<u64, CalcError> {
        evaluate(expr, self.base(), self.word(), self.integer_ans)
    }

    fn view_of(&self, value: u64) -> ProgView {
        ProgView {
            rows: ROWS.map(|base| render(value, base, self.word())),
            value,
            character: as_char(value),
            error: None,
        }
    }

    pub fn preview_programmer(&mut self, expr: &str) -> ProgView {
        // Once edited, the expression is no longer the result on screen.
        if self.integer_shown.as_deref() != Some(expr.trim()) {
            self.integer_shown = None;
        }
        match self.evaluate_integer(expr) {
            Ok(value) => self.view_of(value),
            Err(CalcError::Empty | CalcError::Incomplete) => blank(None),
            Err(error) => blank(Some(error)),
        }
    }

    pub fn commit_programmer(&mut self, expr: &str) -> ProgView {
        let value = match self.evaluate_integer(expr) {
            Ok(value) => value,
            Err(CalcError::Empty) => return blank(None),
            Err(error) => return blank(Some(error)),
        };
        let word = self.word();
        let decimal = render(value, Base::Dec, word);
        if self.integer_shown.as_deref() != Some(expr.trim()) {
            let entry = Entry {
                expr: convert(expr.trim(), self.base(), Base::Dec, word)
                    .unwrap_or_else(|_| expr.trim().into()),
                result: decimal.clone(),
                programmer: true,
                value: None,
            };
            if let Err(e) = self.store.push_history(entry) {
                eprintln!("atolcalc: could not save the history: {e}");
            }
        }
        // Parsing the signed text sign-extends, so a wider word keeps it.
        self.integer_ans = decimal.parse::<i128>().ok().map(|v| v as u64);
        self.integer_shown = Some(render(value, self.base(), word));
        self.view_of(value)
    }

    /// Converts the expression to another base. The base only changes when
    /// the expression can be read, so numbers are never reinterpreted.
    pub fn change_base(&mut self, expr: &str, radix: u8) -> Result<String, CalcError> {
        let converted = convert(expr, self.base(), base_of(radix), self.word())?;
        if self.integer_shown.as_deref() == Some(expr.trim()) {
            self.integer_shown = Some(converted.clone());
        }
        let mut settings = self.settings();
        settings.base = radix;
        self.set_settings(settings);
        Ok(converted)
    }

    /// Changes the word size or sign. A lone value (as left by "=") is cut to
    /// the new word; anything longer stays as typed.
    pub fn change_word(&mut self, expr: &str, bits: u8, signed: bool) -> String {
        let lone = is_lone_value(expr, self.base());
        let old = self.word();
        let value = lone
            .then(|| self.evaluate_integer(expr).ok())
            .flatten()
            .and_then(|v| render(v, Base::Dec, old).parse::<i128>().ok());
        let mut settings = self.settings();
        (settings.word_bits, settings.signed) = (bits, signed);
        self.set_settings(settings);
        let Some(v) = value else {
            return expr.into();
        };
        let text = render(v as u64, self.base(), self.word());
        // The result on screen, only written another way: "=" adds nothing.
        if self.integer_shown.as_deref() == Some(expr.trim()) {
            self.integer_shown = Some(text.clone());
        }
        text
    }

    /// The expression after flipping one bit of its value.
    pub fn flip_bit(&mut self, expr: &str, bit: u8) -> Option<String> {
        let value = match self.evaluate_integer(expr) {
            Ok(value) => value,
            Err(CalcError::Empty) => 0,
            Err(_) => return None,
        };
        let value = toggle_bit(value, bit, self.word());
        Some(render(value, self.base(), self.word()))
    }

    /// What to insert, in the current mode, for a history entry. Empty when
    /// the value cannot be written there without changing it. The digits
    /// inserted stand for the full value of the entry.
    pub fn history_value(&mut self, entry: &Entry) -> String {
        if self.settings.mode != Mode::Programmer {
            if let Some(full) = &entry.value
                && let Ok(value) = self.session.value(full)
            {
                self.session.pin(&entry.result, value);
            }
            let decimal = self.session.format.decimal.to_string();
            return entry.result.replace('.', &decimal);
        }
        let word = self.word();
        let top = i128::from(word.mask());
        let range = if word.signed {
            -(top / 2) - 1..=top / 2
        } else {
            0..=top
        };
        entry
            .result
            .parse::<i128>()
            .ok()
            .filter(|v| range.contains(v))
            .map_or_else(String::new, |v| {
                render(v as u64 & word.mask(), self.base(), word)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    fn controller(dir: &tempfile::TempDir) -> Controller {
        let store = Store::at(dir.path().join("d"), dir.path().join("c"));
        let mut c = Controller::new(store, ',');
        c.set_mode("", Mode::Programmer);
        c
    }
    fn set(c: &mut Controller, base: u8, bits: u8, signed: bool) {
        let mut s = c.settings();
        (s.base, s.word_bits, s.signed) = (base, bits, signed);
        c.set_settings(s);
    }

    #[test]
    fn four_rows_and_character() {
        let dir = tempfile::tempdir().unwrap();
        let view = controller(&dir).preview_programmer("65");
        assert_eq!(view.rows, ["41", "65", "101", "1000001"]);
        assert_eq!(view.character, Some('A'));
        assert!(view.error.is_none());
    }

    #[test]
    fn half_typed_is_blank_and_bad_input_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        assert!(c.preview_programmer("12 and").error.is_none());
        assert!(c.preview_programmer("12 and").rows[1].is_empty());
        assert!(c.preview_programmer("2^3").error.is_some());
        assert!(c.preview_programmer("50%").error.is_some());
    }

    #[test]
    fn history_is_kept_in_decimal_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        set(&mut c, 16, 8, false);
        assert_eq!(c.commit_programmer("F0 or F").rows[0], "FF");
        c.commit_programmer("FF");
        let history = c.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].expr, "240 or 15");
        assert_eq!(history[0].result, "255");
        assert!(history[0].programmer);
    }

    #[test]
    fn typing_the_last_result_again_is_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.commit_programmer("2+3");
        c.preview_programmer("");
        c.preview_programmer("5");
        c.commit_programmer("5");
        assert_eq!(c.history().len(), 2);
    }

    #[test]
    fn changing_the_sign_of_a_result_adds_no_entry() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        set(&mut c, 10, 8, true);
        let shown = c.commit_programmer("200+55").rows[1].clone();
        assert_eq!(shown, "-1");
        let unsigned = c.change_word(&shown, 8, false);
        assert_eq!(unsigned, "255");
        c.preview_programmer(&unsigned);
        c.commit_programmer(&unsigned);
        assert_eq!(c.history().len(), 1);
    }

    #[test]
    fn shrinking_the_word_truncates() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.commit_programmer("300");
        set(&mut c, 10, 8, true);
        assert_eq!(c.preview_programmer("ans").rows[1], "44");
    }

    #[test]
    fn widening_a_negative_result_keeps_its_value() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        set(&mut c, 10, 8, true);
        c.commit_programmer("-1");
        set(&mut c, 10, 32, true);
        assert_eq!(c.preview_programmer("ans").rows[1], "-1");
    }

    #[test]
    fn changing_base_converts_or_stays() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        assert_eq!(c.change_base("10+5", 16), Ok("A+5".into()));
        assert_eq!(c.settings().base, 16);
        assert!(c.change_base("1.5", 2).is_err());
        assert_eq!(c.settings().base, 16);
    }

    #[test]
    fn history_crosses_modes() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        let entry = |result: &str, programmer| Entry {
            expr: String::new(),
            result: result.into(),
            programmer,
            value: None,
        };
        set(&mut c, 16, 64, true);
        assert_eq!(c.history_value(&entry("10", false)), "A");
        assert_eq!(c.history_value(&entry("0.5", false)), "");
        assert_eq!(c.history_value(&entry("1e20", false)), "");
        set(&mut c, 10, 8, false);
        assert_eq!(c.history_value(&entry("-1", true)), "");
        assert_eq!(c.history_value(&entry("300", false)), "");
        c.set_mode("", Mode::Scientific);
        assert_eq!(c.history_value(&entry("-1", true)), "-1");
        assert_eq!(c.history_value(&entry("0.5", false)), "0,5");
    }

    #[test]
    fn flip_bit_rewrites_in_active_base() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        set(&mut c, 16, 8, false);
        assert_eq!(c.flip_bit("", 3), Some("8".into()));
        assert_eq!(c.flip_bit("8+1", 7), Some("89".into()));
        assert_eq!(c.flip_bit("8+", 0), None);
    }

    #[test]
    fn changing_the_word_truncates_a_lone_value() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        assert_eq!(c.change_word("300", 8, true), "44");
        assert_eq!(c.change_word("-1", 16, true), "-1");
        assert_eq!(c.change_word("1+2", 8, true), "1+2");
    }

    #[test]
    fn changing_the_word_never_freezes_an_expression() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        set(&mut c, 10, 8, false);
        assert_eq!(c.change_word("not0", 16, false), "not0");
        assert_eq!(c.preview_programmer("not0").rows[1], "65535");
        assert_eq!(c.change_word("1and2", 8, false), "1and2");
        assert_eq!(c.change_word("−5", 8, false), "251");
    }
}
