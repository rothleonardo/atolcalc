//! What the interface asks of the engine and the disk.

mod converter;
mod programmer;
pub use converter::CURRENCY;
pub use programmer::ProgView;

use crate::rates::{self, Rates};
use crate::storage::{AngleSetting, Entry, Mode, Settings, Store};
use atolcalc_core::{AngleUnit, CalcError, Notation, Session};

pub enum MemoryOp {
    Add,
    Sub,
    Recall,
    Clear,
}

/// What the display shows below the expression.
pub struct View {
    pub result: String,
    pub error: Option<CalcError>,
}

pub struct Controller {
    session: Session,
    store: Store,
    settings: Settings,
    /// Last programmer result, sign-extended to 64 bits.
    integer_ans: Option<u64>,
    /// That result as shown, so a second "=" is not saved twice.
    integer_shown: Option<String>,
    /// The expressions of the modes that are not on screen.
    parked: [String; 3],
    rates: Option<Rates>,
    /// The history as last listed, so a click picks the row that was seen.
    listed: Vec<Entry>,
}

fn ok(result: String) -> View {
    View {
        result,
        error: None,
    }
}

fn failed(error: CalcError) -> View {
    View {
        result: String::new(),
        error: Some(error),
    }
}

impl Controller {
    pub fn new(store: Store, decimal: char) -> Controller {
        let settings = store.load_settings();
        let saved_rates = rates::load(store.data_dir());
        let mut controller = Controller {
            session: Session::new(),
            store,
            settings,
            integer_ans: None,
            integer_shown: None,
            parked: Default::default(),
            rates: saved_rates,
            listed: Vec::new(),
        };
        controller.session.format.decimal = decimal;
        controller.apply_settings();
        controller
    }

    fn apply_settings(&mut self) {
        self.session.angle = match self.settings.angle {
            AngleSetting::Degrees => AngleUnit::Degrees,
            AngleSetting::Radians => AngleUnit::Radians,
            AngleSetting::Gradians => AngleUnit::Gradians,
        };
        self.session.format.digits = self.settings.digits;
        self.session.format.notation = if self.settings.scientific {
            Notation::Scientific
        } else {
            Notation::Auto
        };
    }

    /// Opens `mode` and returns the expression it had.
    pub fn set_mode(&mut self, expr: &str, mode: Mode) -> String {
        let current = self.settings.mode;
        if mode == current {
            return expr.into();
        }
        self.parked[current as usize] = expr.into();
        let mut settings = self.settings();
        settings.mode = mode;
        self.set_settings(settings);
        std::mem::take(&mut self.parked[mode as usize])
    }

    /// The live result. Half-typed input shows nothing rather than an error.
    pub fn preview(&mut self, expr: &str) -> View {
        self.session.input_changed(expr);
        match self.session.preview(expr) {
            Ok(result) => ok(result),
            Err(CalcError::Empty | CalcError::Incomplete | CalcError::UnknownName(_)) => {
                ok(String::new())
            }
            Err(error) => failed(error),
        }
    }

    pub fn commit(&mut self, expr: &str) -> View {
        // A second Enter must not replace `ans` with the rounded digits.
        if self.session.is_result(expr) {
            return ok(expr.trim().into());
        }
        match self.session.commit(expr) {
            Ok(result) => {
                let result_text = result.replace(self.session.format.decimal, ".");
                let full = self.session.full_result();
                let entry = Entry {
                    expr: expr.trim().into(),
                    value: full,
                    result: result_text,
                    programmer: false,
                };
                if let Err(e) = self.store.push_history(entry) {
                    eprintln!("atolcalc: could not save the history: {e}");
                }
                ok(result)
            }
            Err(CalcError::Empty) => ok(String::new()),
            Err(error) => failed(error),
        }
    }
}

impl Controller {
    /// Reads the history; a later `picked` refers to this list.
    pub fn history(&mut self) -> Vec<Entry> {
        self.listed = self.store.load_history();
        self.listed.clone()
    }

    /// What to insert for row `index` of the history last listed.
    pub fn picked(&mut self, index: usize) -> String {
        match self.listed.get(index).cloned() {
            Some(entry) => self.history_value(&entry),
            None => String::new(),
        }
    }

    pub fn clear_history(&mut self) {
        if let Err(e) = self.store.clear_history() {
            eprintln!("atolcalc: could not clear the history: {e}");
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    pub fn set_settings(&mut self, settings: Settings) {
        if let Err(e) = self.store.save_settings(&settings) {
            eprintln!("atolcalc: could not save the settings: {e}");
        }
        self.settings = settings;
        self.apply_settings();
    }

    /// `Recall` returns the memory as the result, ready to insert.
    pub fn memory(&mut self, op: MemoryOp, expr: &str) -> View {
        let outcome = match op {
            MemoryOp::Add => self.session.memory_add(expr),
            MemoryOp::Sub => self.session.memory_sub(expr),
            MemoryOp::Clear => {
                self.session.memory_clear();
                Ok(())
            }
            MemoryOp::Recall => {
                let decimal = self.session.format.decimal.to_string();
                let memory = self.session.memory_recall().unwrap_or_default();
                return ok(memory.replace('.', &decimal));
            }
        };
        match outcome {
            Ok(()) => self.preview(expr),
            Err(CalcError::Empty) => ok(String::new()),
            Err(error) => failed(error),
        }
    }
}

/// Replaces the selection with `insert`; with nothing to insert, deletes the
/// selection or the character before the cursor. Offsets are in bytes.
/// Returns the new text and cursor.
pub fn edit(text: &str, anchor: usize, cursor: usize, insert: &str) -> (String, usize) {
    let boundary = |mut i: usize| {
        i = i.min(text.len());
        while !text.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let (anchor, cursor) = (boundary(anchor), boundary(cursor));
    let (mut start, end) = (anchor.min(cursor), anchor.max(cursor));
    if insert.is_empty() && start == end {
        start = text[..start]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
    }
    let new = format!("{}{insert}{}", &text[..start], &text[end..]);
    (new, start + insert.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Entry;

    fn controller(dir: &tempfile::TempDir, decimal: char) -> Controller {
        Controller::new(
            Store::at(dir.path().join("d"), dir.path().join("c")),
            decimal,
        )
    }
    fn saved(dir: &tempfile::TempDir) -> Vec<Entry> {
        Store::at(dir.path().join("d"), dir.path().join("c")).load_history()
    }

    #[test]
    fn incomplete_preview_is_blank() {
        let dir = tempfile::tempdir().unwrap();
        let view = controller(&dir, '.').preview("12*");
        assert_eq!((view.result.as_str(), view.error), ("", None));
    }

    #[test]
    fn commit_incomplete_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let view = controller(&dir, '.').commit("12*");
        assert_eq!(view.error, Some(CalcError::Incomplete));
    }

    #[test]
    fn commit_saves_history() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(controller(&dir, '.').commit(" 2+3 ").result, "5");
        let entry = Entry {
            expr: "2+3".into(),
            result: "5".into(),
            programmer: false,
            value: None,
        };
        assert_eq!(saved(&dir), [entry]);
    }

    #[test]
    fn invalid_commit_saves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        c.commit("1/0");
        c.commit("");
        assert!(saved(&dir).is_empty());
    }

    #[test]
    fn portuguese_decimal() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(controller(&dir, ',').commit("0.1+0.2").result, "0,3");
        assert_eq!(saved(&dir)[0].result, "0.3");
    }

    #[test]
    fn editing_at_the_cursor() {
        assert_eq!(edit("12", 1, 1, "+"), ("1+2".into(), 2));
        assert_eq!(edit("1234", 3, 1, "9"), ("194".into(), 2));
        assert_eq!(edit("2×", 3, 3, ""), ("2".into(), 1));
        assert_eq!(edit("", 0, 0, ""), (String::new(), 0));
        assert_eq!(edit("√4", 99, 99, ""), ("√".into(), 3));
    }

    #[test]
    fn settings_apply_immediately_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        let mut settings = c.settings();
        settings.angle = AngleSetting::Radians;
        settings.digits = 4;
        c.set_settings(settings);
        assert_eq!(c.preview("sin(pi/2)").result, "1");
        assert_eq!(c.preview("1/3").result, "0.3333");
        assert_eq!(
            controller(&dir, '.').settings().angle,
            AngleSetting::Radians
        );
    }

    #[test]
    fn memory_operations() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, ',');
        c.memory(MemoryOp::Add, "2,5");
        c.memory(MemoryOp::Add, "");
        c.memory(MemoryOp::Sub, "1");
        assert_eq!(c.memory(MemoryOp::Recall, "").result, "1,5");
        assert_eq!(
            c.memory(MemoryOp::Add, "1/0").error,
            Some(CalcError::DivisionByZero)
        );
        c.memory(MemoryOp::Clear, "");
        assert_eq!(c.memory(MemoryOp::Recall, "").result, "");
    }

    #[test]
    fn recall_and_history_keep_the_full_value() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, ',');
        c.memory(MemoryOp::Add, "2/3");
        let recalled = c.memory(MemoryOp::Recall, "").result;
        assert_eq!(recalled, "0,666666666667");
        assert_eq!(c.preview(&format!("{recalled}*3")).result, "2");
        c.commit("1/7");
        c.commit("2+2");
        let mut again = controller(&dir, ',');
        again.history();
        assert_eq!(again.picked(0), "4");
        let seventh = again.picked(1);
        assert_eq!(seventh, "0,142857142857");
        assert_eq!(again.preview(&format!("{seventh}*7")).result, "1");
        assert_eq!(saved(&dir)[0].value, None);
    }

    #[test]
    fn a_click_picks_the_row_on_screen() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        c.commit("1+1");
        c.history();
        // Another window adds an entry after this one listed the history.
        controller(&dir, '.').commit("5+5");
        assert_eq!(c.picked(0), "2");
    }

    #[test]
    fn history_is_listed_and_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        c.commit("1+1");
        assert_eq!(c.history().len(), 1);
        c.clear_history();
        assert!(c.history().is_empty());
        assert!(saved(&dir).is_empty());
    }

    #[test]
    fn second_enter_keeps_the_full_value() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        let shown = c.commit("1/3").result;
        assert_eq!(c.commit(&shown).result, shown);
        assert_eq!(c.preview(&format!("{shown}*3")).result, "1");
        assert_eq!(saved(&dir).len(), 1);
    }

    #[test]
    fn digits_typed_after_clearing_are_literal() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir, '.');
        assert_eq!(c.commit("4.9999999999999").result, "5");
        c.preview("");
        c.preview("5");
        assert_eq!(c.preview("5-5").result, "0");
    }
}
