//! Converter mode: units and currencies.

use super::{Controller, View, failed, ok};
use crate::rates::{self, Rates};
use crate::storage::Entry;
use atolcalc_core::CalcError;
use atolcalc_core::units::{self, CATEGORIES, Category};

pub const CURRENCY: &str = "currency";

impl Controller {
    /// The unit category, or `None` for currencies.
    fn unit_category(&self) -> Option<&'static Category> {
        CATEGORIES.iter().find(|c| c.id == self.category())
    }

    /// The saved category, if it exists.
    pub fn category(&self) -> &str {
        let saved = self.settings.category.as_str();
        if saved == CURRENCY || CATEGORIES.iter().any(|c| c.id == saved) {
            saved
        } else {
            CATEGORIES[0].id
        }
    }

    /// Ids and symbols of the units of the current category.
    pub fn unit_options(&self) -> Vec<(String, String)> {
        match self.unit_category() {
            Some(c) => c
                .units
                .iter()
                .map(|u| (u.id.into(), u.symbol.into()))
                .collect(),
            None => self
                .rates
                .iter()
                .flat_map(|r| r.per_euro.keys())
                .map(|code| (code.clone(), code.clone()))
                .collect(),
        }
    }

    pub fn symbol(&self, id: &str) -> String {
        self.unit_category()
            .and_then(|c| c.units.iter().find(|u| u.id == id))
            .map_or_else(|| id.into(), |u| u.symbol.into())
    }

    /// The units to convert from and to.
    pub fn units(&self) -> (String, String) {
        let default = match self.unit_category() {
            Some(c) => c.default,
            None => ("EUR", "USD"),
        };
        let known: Vec<String> = self.unit_options().into_iter().map(|u| u.0).collect();
        self.settings
            .pairs
            .get(self.category())
            // Without rates there is nothing to check a currency against.
            .filter(|(a, b)| known.is_empty() || known.contains(a) && known.contains(b))
            .cloned()
            .unwrap_or_else(|| (default.0.into(), default.1.into()))
    }

    pub fn set_category(&mut self, id: &str) {
        let mut settings = self.settings();
        settings.category = id.into();
        self.set_settings(settings);
    }

    pub fn set_units(&mut self, from: &str, to: &str) {
        let mut settings = self.settings();
        settings
            .pairs
            .insert(self.category().into(), (from.into(), to.into()));
        self.set_settings(settings);
    }

    pub fn swap_units(&mut self) {
        let (from, to) = self.units();
        self.set_units(&to, &from);
    }

    pub fn set_rates(&mut self, rates: Rates) {
        if let Err(e) = rates::save(self.store.data_dir(), &rates) {
            eprintln!("atolcalc: could not save the rates: {e}");
        }
        self.rates = Some(rates);
    }

    pub fn rates_date(&self) -> Option<String> {
        self.rates.as_ref().map(|r| r.date.clone())
    }

    fn converted(&mut self, expr: &str) -> Result<String, CalcError> {
        let (from, to) = self.units();
        let Some(category) = self.unit_category() else {
            return match &self.rates {
                Some(rates) => rates::convert(&mut self.session, expr, rates, &from, &to),
                None => Err(CalcError::Empty),
            };
        };
        let find = |id: &str| {
            category
                .units
                .iter()
                .find(|u| u.id == id)
                .ok_or_else(|| CalcError::UnknownName(id.into()))
        };
        let (from, to) = (find(&from)?, find(&to)?);
        let value = self.session.value(expr)?;
        let result = units::convert(self.session.engine(), &value, from, to)?;
        Ok(self.session.show(&result))
    }

    pub fn preview_conversion(&mut self, expr: &str) -> View {
        match self.converted(expr) {
            Ok(result) => ok(result),
            Err(CalcError::Empty | CalcError::Incomplete | CalcError::UnknownName(_)) => {
                ok(String::new())
            }
            Err(error) => failed(error),
        }
    }

    /// Records the conversion. The value typed stays on screen.
    pub fn commit_conversion(&mut self, expr: &str) -> View {
        let result = match self.converted(expr) {
            Ok(result) => result,
            Err(CalcError::Empty) => return ok(String::new()),
            Err(error) => return failed(error),
        };
        let (from, to) = self.units();
        let entry = Entry {
            expr: format!(
                "{} {} → {}",
                expr.trim(),
                self.symbol(&from),
                self.symbol(&to)
            ),
            result: result.replace(self.session.format.decimal, "."),
            programmer: false,
            value: None,
        };
        if let Err(e) = self.store.push_history(entry) {
            eprintln!("atolcalc: could not save the history: {e}");
        }
        ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{Mode, Store};

    fn store(dir: &tempfile::TempDir) -> Store {
        Store::at(dir.path().join("d"), dir.path().join("c"))
    }
    fn controller(dir: &tempfile::TempDir) -> Controller {
        let mut c = Controller::new(store(dir), ',');
        c.set_mode("", Mode::Converter);
        c
    }
    fn rates() -> Rates {
        crate::rates::parse(
            r#"{"base":"EUR","date":"2026-12-08","rates":{"BRL":6.2513,"USD":1.0846}}"#,
        )
        .unwrap()
    }

    #[test]
    fn value_is_an_expression() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.set_units("km", "m");
        assert_eq!(c.preview_conversion("2*5").result, "10000");
        assert_eq!(c.preview_conversion("1,5").result, "1500");
        assert!(c.preview_conversion("2*").result.is_empty());
        assert!(c.preview_conversion("1/0").error.is_some());
    }

    #[test]
    fn units_are_remembered_per_category() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        assert_eq!(c.units(), ("km".into(), "mi".into()));
        c.set_units("m", "ft");
        c.set_category("mass");
        assert_eq!(c.units(), ("kg".into(), "lb".into()));
        c.swap_units();
        c.set_category("length");
        assert_eq!(c.units(), ("m".into(), "ft".into()));
        let mut again = Controller::new(store(&dir), ',');
        again.set_category("mass");
        assert_eq!(again.units(), ("lb".into(), "kg".into()));
    }

    #[test]
    fn unknown_saved_choices_fall_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(&dir).load_settings();
        s.category = "nonsense".into();
        s.pairs
            .insert("length".into(), ("parsec".into(), "m".into()));
        s.pairs
            .insert("currency".into(), ("ARS".into(), "BRL".into()));
        store(&dir).save_settings(&s).unwrap();
        let mut c = controller(&dir);
        assert_eq!(c.category(), "length");
        assert_eq!(c.units(), ("km".into(), "mi".into()));
        c.set_category("currency");
        c.set_rates(rates());
        assert_eq!(c.units(), ("EUR".into(), "USD".into()));
    }

    #[test]
    fn commit_saves_labelled_history_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.commit_conversion("10");
        c.commit_conversion("10");
        let history = c.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].expr, "10 km → mi");
        assert_eq!(history[0].result, "6.21371192237");
    }

    #[test]
    fn currency_without_rates_is_blank_then_converts() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.set_category("currency");
        let view = c.preview_conversion("10");
        assert!(view.result.is_empty() && view.error.is_none());
        assert_eq!(c.rates_date(), None);
        c.set_rates(rates());
        c.set_units("USD", "BRL");
        assert_eq!(c.preview_conversion("10").result, "57,6369168357");
        assert_eq!(c.rates_date(), Some("2026-12-08".into()));
        // Saved: the next start has them without any network.
        let again = Controller::new(store(&dir), ',');
        assert_eq!(again.rates_date(), Some("2026-12-08".into()));
    }

    #[test]
    fn three_modes_keep_their_expressions() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        assert_eq!(c.set_mode("5", Mode::Scientific), "");
        assert_eq!(c.set_mode("1+1", Mode::Programmer), "");
        assert_eq!(c.set_mode("3", Mode::Converter), "5");
        assert_eq!(c.set_mode("5", Mode::Scientific), "1+1");
        assert_eq!(c.set_mode("1+1", Mode::Programmer), "3");
        assert_eq!(c.set_mode("3", Mode::Programmer), "3");
        assert_eq!(store(&dir).load_settings().mode, Mode::Programmer);
    }

    #[test]
    fn visiting_the_converter_keeps_the_calculator_precision() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = controller(&dir);
        c.set_mode("", Mode::Scientific);
        let shown = c.commit("1/3").result;
        let parked = c.set_mode(&shown, Mode::Converter);
        c.preview_conversion(&parked);
        c.preview_conversion("7");
        c.commit_conversion("7");
        assert_eq!(c.set_mode("7", Mode::Scientific), shown);
        assert_eq!(c.preview(&format!("{shown}*3")).result, "1");
        // In the converter, digits are always taken as typed.
        c.set_units("m", "m");
        assert_eq!(
            c.preview_conversion(&format!("{shown}*3")).result,
            "0,999999999999"
        );
    }
}
