use crate::eval::add;
use crate::{
    AngleUnit, CalcError, Engine, Env, FormatOptions, Notation, Number, Stmt, functions, parse,
};
use std::collections::BTreeMap;

/// Calculator state that lasts while the program runs.
pub struct Session {
    pub angle: AngleUnit,
    pub format: FormatOptions,
    engine: Engine,
    /// User variables, plus "ans" with the full value of the last result.
    vars: BTreeMap<String, Number>,
    /// The last result as it was shown.
    shown: Option<String>,
    memory: Option<Number>,
    /// Full values of numbers inserted rounded, from memory or history.
    pins: BTreeMap<String, Number>,
}

/// Pins kept at most; older ones are dropped all at once.
const MAX_PINS: usize = 32;

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session {
            angle: AngleUnit::Degrees,
            format: FormatOptions::default(),
            engine: Engine::new(),
            vars: BTreeMap::new(),
            shown: None,
            memory: None,
            pins: BTreeMap::new(),
        }
    }

    /// True when `src` is just the last result, still on screen.
    pub fn is_result(&self, src: &str) -> bool {
        self.shown.as_deref() == Some(src.trim())
    }

    /// Call as the input changes: once it no longer starts with the last
    /// result, digits typed later are taken literally.
    pub fn input_changed(&mut self, src: &str) {
        let keeps = self
            .shown
            .as_deref()
            .is_some_and(|shown| src.trim_start().starts_with(shown));
        if !keeps {
            self.shown = None;
        }
    }

    /// When the input continues from the last result, uses its full value
    /// instead of the rounded digits on screen.
    fn continue_from_result(&self, src: &str) -> String {
        let Some(shown) = &self.shown else {
            return src.into();
        };
        let Some(rest) = src.trim_start().strip_prefix(shown.as_str()) else {
            return src.into();
        };
        let operator = rest.trim_start().chars().next();
        let continues = match operator {
            Some('+' | '-' | '−' | '*' | '×' | '/' | '÷') => true,
            // "-8^2" means -(8^2), so a negative result stays as typed.
            Some('^' | '!' | '%') => !shown.starts_with('-'),
            _ => false,
        };
        if continues {
            format!("ans{rest}")
        } else {
            src.into()
        }
    }

    fn evaluate(&mut self, src: &str) -> Result<(Option<String>, Number), CalcError> {
        let (name, expr) = match parse(src)? {
            Stmt::Expr(expr) => (None, expr),
            Stmt::Assign(name, expr) => (Some(name), expr),
        };
        if let Some(name) = &name {
            let reserved = functions::is_function(name)
                || functions::is_constant(name)
                || name == "ans"
                || name == "mod";
            if reserved {
                return Err(CalcError::ReservedName(name.clone()));
            }
        }
        let env = Env {
            angle: self.angle,
            vars: &self.vars,
            pins: &self.pins,
        };
        Ok((name, self.engine.eval(&expr, &env)?))
    }

    /// The full value of `src` exactly as typed, changing nothing.
    pub fn value(&mut self, src: &str) -> Result<Number, CalcError> {
        Ok(self.evaluate(src)?.1)
    }

    /// A value written with the session's format.
    pub fn show(&mut self, value: &Number) -> String {
        self.engine.format(value, &self.format)
    }

    pub fn engine(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// The result of `src`, changing nothing.
    pub fn preview(&mut self, src: &str) -> Result<String, CalcError> {
        let src = self.continue_from_result(src);
        let (_, value) = self.evaluate(&src)?;
        Ok(self.engine.format(&value, &self.format))
    }

    /// The result of `src`, which becomes `ans` (and the variable, if any).
    pub fn commit(&mut self, src: &str) -> Result<String, CalcError> {
        let src = self.continue_from_result(src);
        let (name, value) = self.evaluate(&src)?;
        let text = self.engine.format(&value, &self.format);
        if let Some(name) = name {
            self.vars.insert(name, value.clone());
        }
        self.vars.insert("ans".into(), value);
        self.shown = Some(text.clone());
        Ok(text)
    }

    fn accumulate(&mut self, src: &str, negate: bool) -> Result<(), CalcError> {
        let src = self.continue_from_result(src);
        let (_, value) = self.evaluate(&src)?;
        let value = if negate { value.neg() } else { value };
        self.memory = Some(match &self.memory {
            Some(memory) => add(memory, &value)?,
            None => value,
        });
        Ok(())
    }

    pub fn memory_add(&mut self, src: &str) -> Result<(), CalcError> {
        self.accumulate(src, false)
    }

    pub fn memory_sub(&mut self, src: &str) -> Result<(), CalcError> {
        self.accumulate(src, true)
    }

    /// The memory with "." as decimal point, ready to be typed back. The
    /// digits typed back stand for the full value.
    pub fn memory_recall(&mut self) -> Option<String> {
        let options = FormatOptions {
            decimal: '.',
            ..self.format
        };
        let memory = self.memory.clone()?;
        let text = self.engine.format(&memory, &options);
        self.pin(&text, memory);
        Some(text)
    }

    /// From now on the number written `text` (with either decimal point)
    /// stands for `value`.
    pub fn pin(&mut self, text: &str, value: Number) {
        let key = text.trim().trim_start_matches(['-', '−']).replace(',', ".");
        if self.pins.len() >= MAX_PINS {
            self.pins.clear();
        }
        self.pins.insert(key, value.abs());
    }

    /// The last result with every digit, as text that reads back exactly;
    /// `None` when the result on screen already shows every digit.
    pub fn full_result(&mut self) -> Option<String> {
        let options = FormatOptions {
            digits: u8::MAX,
            notation: Notation::Scientific,
            decimal: '.',
        };
        let ans = self.vars.get("ans")?.clone();
        let text = self.engine.format(&ans, &options);
        let mantissa = text.split('e').next().unwrap_or_default();
        let digits = mantissa.chars().filter(char::is_ascii_digit).count();
        (digits > usize::from(self.format.digits)).then_some(text)
    }

    pub fn memory_clear(&mut self) {
        self.memory = None;
    }
}
