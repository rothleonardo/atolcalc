mod controller;
mod rates;
mod storage;
mod theme;

use atolcalc_core::CalcError;
use controller::{Controller, MemoryOp, ProgView, View};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use storage::{AngleSetting, Mode, Settings, ThemeSetting};

slint::include_modules!();

/// Where a finished download leaves its reply.
type Mailbox = Arc<Mutex<Option<Result<rates::Rates, rates::FetchError>>>>;
/// Starts a download; it ends by invoking `rates-arrived` on the window.
type Download = Rc<dyn Fn(&AppWindow, Mailbox)>;

/// Downloads in a thread, so the window never waits for the network.
fn download_in_background(window: &AppWindow, mailbox: Mailbox) {
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let reply = rates::fetch(rates::SERVICE);
        if let Ok(mut slot) = mailbox.lock() {
            *slot = Some(reply);
        }
        // Fails only if the window is already gone.
        let _ = weak.upgrade_in_event_loop(|window| window.invoke_rates_arrived());
    });
}

/// The download state shared by the converter callbacks.
#[derive(Clone)]
struct Quotes {
    download: Download,
    mailbox: Mailbox,
    /// Currencies were already opened in this run.
    requested: Rc<std::cell::Cell<bool>>,
}

impl Quotes {
    fn start(&self, window: &AppWindow) {
        self.requested.set(true);
        window.set_rates_state("loading".into());
        (self.download)(window, self.mailbox.clone());
    }
}

/// `2026-12-08` as `08/12/2026`.
fn local_date(date: &str) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    match parts.as_slice() {
        [year, month, day] => format!("{day}/{month}/{year}"),
        _ => date.into(),
    }
}

fn show_converter(window: &AppWindow, controller: &Controller) {
    let (from, to) = controller.units();
    window.set_category(controller.category().into());
    window.set_from_label(controller.symbol(&from).into());
    window.set_to_label(controller.symbol(&to).into());
    let date = controller.rates_date().map(|d| local_date(&d));
    window.set_rates_date(date.unwrap_or_default().into());
}

/// True when currencies have just come on screen for the first time.
fn needs_rates(controller: &Controller, quotes: &Quotes) -> bool {
    controller.settings().mode == Mode::Converter
        && controller.category() == controller::CURRENCY
        && !quotes.requested.get()
}

/// The first locale variable that is set, as POSIX orders them.
fn is_portuguese() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .is_some_and(|locale| locale.starts_with("pt"))
}

fn show(window: &AppWindow, view: View) {
    let (error, detail) = match view.error {
        None => ("", String::new()),
        Some(CalcError::Empty) => ("", String::new()),
        Some(CalcError::Incomplete) => ("incomplete", String::new()),
        Some(CalcError::Syntax) => ("syntax", String::new()),
        Some(CalcError::UnknownName(name)) => ("unknown", name),
        Some(CalcError::ReservedName(name)) => ("reserved", name),
        Some(CalcError::DivisionByZero) => ("div0", String::new()),
        Some(CalcError::Domain) => ("domain", String::new()),
        Some(CalcError::TooLarge) => ("large", String::new()),
    };
    window.set_result(view.result.into());
    window.set_error(error.into());
    window.set_error_detail(detail.into());
}

fn color(c: theme::Rgb) -> slint::Color {
    slint::Color::from_rgb_u8(c.0, c.1, c.2)
}

fn apply_theme(window: &AppWindow, palette: &theme::Palette) {
    let t = window.global::<Theme>();
    t.set_background(color(palette.background));
    t.set_surface(color(palette.surface));
    t.set_surface_container(color(palette.surface_container));
    t.set_foreground(color(palette.foreground));
    t.set_foreground_muted(color(palette.foreground_muted));
    t.set_primary(color(palette.primary));
    t.set_on_accent(color(palette.on_accent));
    t.set_error(color(palette.error));
}

/// Binary digits in groups of four, from the right.
fn grouped(digits: &str) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(4) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn show_programmer(window: &AppWindow, controller: &Controller, view: ProgView) {
    let bits: Vec<bool> = (0..controller.word().bits)
        .map(|i| view.value >> i & 1 == 1)
        .collect();
    let [hex, dec, oct, bin] = view.rows;
    // The result, used by copy, is the row of the active base.
    let result = match controller.base().radix() {
        16 => hex.clone(),
        8 => oct.clone(),
        2 => bin.clone(),
        _ => dec.clone(),
    };
    let rows: Vec<slint::SharedString> =
        vec![hex.into(), dec.into(), oct.into(), grouped(&bin).into()];
    window.set_rows(Rc::new(slint::VecModel::from(rows)).into());
    window.set_bits(Rc::new(slint::VecModel::from(bits)).into());
    let character = view.character.map(String::from).unwrap_or_default();
    window.set_character(character.into());
    show(
        window,
        View {
            result,
            error: view.error,
        },
    );
}

fn refresh(window: &AppWindow, controller: &mut Controller) {
    let expression = window.get_expression();
    if controller.settings().mode == Mode::Converter {
        show_converter(window, controller);
        show(window, controller.preview_conversion(&expression));
    } else if controller.settings().mode == Mode::Programmer {
        let view = controller.preview_programmer(&expression);
        show_programmer(window, controller, view);
    } else {
        show(window, controller.preview(&expression));
    }
}

/// Replaces the whole expression, with the cursor at the end.
fn set_expression(window: &AppWindow, text: &str) {
    window.set_expression(text.into());
    window.invoke_set_cursor(text.len() as i32);
}

/// Confirms the expression; on success the result becomes the expression.
fn commit(window: &AppWindow, controller: &mut Controller) {
    if controller.settings().mode == Mode::Converter {
        let view = controller.commit_conversion(&window.get_expression());
        show(window, view);
        show_history(window, controller);
        return;
    }
    if controller.settings().mode == Mode::Programmer {
        let view = controller.commit_programmer(&window.get_expression());
        let done = view.error.is_none() && !view.rows[0].is_empty();
        show_programmer(window, controller, view);
        if done {
            set_expression(window, &window.get_result());
            show_history(window, controller);
        }
        return;
    }
    let view = controller.commit(&window.get_expression());
    if view.error.is_none() && !view.result.is_empty() {
        set_expression(window, &view.result);
        show_history(window, controller);
    }
    show(window, view);
}

fn insert(window: &AppWindow, controller: &mut Controller, text: &str) {
    let (new, cursor) = controller::edit(
        &window.get_expression(),
        window.get_anchor().max(0) as usize,
        window.get_cursor().max(0) as usize,
        text,
    );
    window.set_expression(new.into());
    window.invoke_set_cursor(cursor as i32);
    refresh(window, controller);
}

const ANGLES: [AngleSetting; 3] = [
    AngleSetting::Degrees,
    AngleSetting::Radians,
    AngleSetting::Gradians,
];
const THEMES: [ThemeSetting; 3] = [ThemeSetting::Auto, ThemeSetting::Light, ThemeSetting::Dark];

fn show_history(window: &AppWindow, controller: &mut Controller) {
    let decimal = window.get_decimal();
    let rows: Vec<HistoryRow> = controller
        .history()
        .into_iter()
        .map(|e| HistoryRow {
            // Programmer entries are written in decimal.
            expr: if e.programmer {
                format!("DEC: {}", e.expr).into()
            } else {
                e.expr.into()
            },
            result: e.result.replace('.', &decimal).into(),
        })
        .collect();
    window.set_history(Rc::new(slint::VecModel::from(rows)).into());
}

fn show_settings(window: &AppWindow, settings: &Settings) {
    let angle = ANGLES.iter().position(|a| *a == settings.angle);
    let theme = THEMES.iter().position(|t| *t == settings.theme);
    window.set_angle(angle.unwrap_or(0) as i32);
    window.set_theme_choice(theme.unwrap_or(0) as i32);
    window.set_digits(settings.digits.into());
    window.set_scientific_notation(settings.scientific);
    window.set_programmer(settings.mode == Mode::Programmer);
    window.set_converter(settings.mode == Mode::Converter);
    window.set_base(settings.base.into());
    window.set_word_bits(settings.word_bits.into());
    window.set_signed(settings.signed);
}

/// Inserts a stored value; a negative one is wrapped when it joins other text.
fn insert_value(window: &AppWindow, controller: &mut Controller, value: &str) {
    if value.starts_with('-') && !window.get_expression().is_empty() {
        insert(window, controller, &format!("({value})"));
    } else if !value.is_empty() {
        insert(window, controller, value);
    }
}

fn change_settings(
    window: &AppWindow,
    controller: &mut Controller,
    change: impl FnOnce(&mut Settings),
) {
    let mut settings = controller.settings();
    let theme = settings.theme;
    change(&mut settings);
    if settings.theme != theme {
        apply_theme(window, &theme::resolve(settings.theme));
    }
    show_settings(window, &settings);
    controller.set_settings(settings);
    refresh(window, controller);
}

fn change_word(window: &AppWindow, controller: &mut Controller, bits: u8, signed: bool) {
    let expression = controller.change_word(&window.get_expression(), bits, signed);
    show_settings(window, &controller.settings());
    set_expression(window, &expression);
    refresh(window, controller);
}

/// Connects a callback to a function of the window and the controller.
macro_rules! connect {
    ($window:ident, $controller:ident, $on:ident, |$w:ident, $c:ident $(, $arg:ident)?| $body:expr) => {
        $window.$on({
            let (weak, controller) = ($window.as_weak(), $controller.clone());
            move |$($arg)?| {
                if let Some($w) = weak.upgrade() {
                    let $c = &mut *controller.borrow_mut();
                    $body
                }
            }
        });
    };
}

/// Opens the list of categories or units; false when there is nothing to list.
fn open_picker(window: &AppWindow, controller: &Controller, which: slint::SharedString) -> bool {
    let options: Vec<(String, String)> = if which == "category" {
        atolcalc_core::units::CATEGORIES
            .iter()
            .map(|c| c.id)
            .chain([controller::CURRENCY])
            .map(|id| (id.into(), id.into()))
            .collect()
    } else {
        controller.unit_options()
    };
    let options: Vec<Choice> = options
        .into_iter()
        .map(|(id, label)| Choice {
            id: id.into(),
            label: label.into(),
        })
        .collect();
    if options.is_empty() {
        return false;
    }
    // Start on what is chosen now.
    let (from, to) = controller.units();
    let chosen = match which.as_str() {
        "category" => controller.category().to_string(),
        "from" => from,
        _ => to,
    };
    let index = options.iter().position(|o| o.id == chosen.as_str());
    window.set_picker_index(index.unwrap_or(0) as i32);
    window.set_options(Rc::new(slint::VecModel::from(options)).into());
    window.set_panel("".into());
    window.set_picker(which);
    true
}

/// Opens the mode, or goes back to the calculator if it is already open.
fn toggle(window: &AppWindow, controller: &mut Controller, mode: Mode) {
    let target = if controller.settings().mode == mode {
        Mode::Scientific
    } else {
        mode
    };
    let other = controller.set_mode(&window.get_expression(), target);
    show_settings(window, &controller.settings());
    window.set_scientific_open(false);
    window.set_picker("".into());
    set_expression(window, &other);
    refresh(window, controller);
}

fn wire(window: &AppWindow, controller: Rc<RefCell<Controller>>, download: Download) {
    let quotes = Quotes {
        download,
        mailbox: Mailbox::default(),
        requested: Rc::default(),
    };
    show_history(window, &mut controller.borrow_mut());
    show_settings(window, &controller.borrow().settings());
    // Open in the mode used last.
    refresh(window, &mut controller.borrow_mut());

    connect!(window, controller, on_edited, |w, c| refresh(&w, c));
    connect!(window, controller, on_commit, |w, c| commit(&w, c));
    connect!(
        window,
        controller,
        on_press,
        |w, c, key| match key.as_str() {
            "=" => commit(&w, c),
            "clear" => {
                set_expression(&w, "");
                refresh(&w, c);
            }
            "back" => insert(&w, c, ""),
            text => insert(&w, c, text),
        }
    );
    connect!(window, controller, on_memory, |w, c, op| {
        let op = match op.as_str() {
            "M+" => MemoryOp::Add,
            "M−" => MemoryOp::Sub,
            "MR" => MemoryOp::Recall,
            _ => MemoryOp::Clear,
        };
        let recall = matches!(op, MemoryOp::Recall);
        let view = c.memory(op, &w.get_expression());
        if recall {
            insert_value(&w, c, &view.result);
        } else {
            show(&w, view);
        }
    });
    connect!(window, controller, on_pick, |w, c, index| {
        let value = c.picked(index.max(0) as usize);
        insert_value(&w, c, &value);
    });
    window.on_toggle_mode({
        let (weak, controller) = (window.as_weak(), controller.clone());
        move || {
            if let Some(w) = weak.upgrade() {
                toggle(&w, &mut controller.borrow_mut(), Mode::Programmer);
            }
        }
    });
    window.on_toggle_converter({
        let (weak, controller, quotes) = (window.as_weak(), controller.clone(), quotes.clone());
        move || {
            let Some(w) = weak.upgrade() else {
                return;
            };
            toggle(&w, &mut controller.borrow_mut(), Mode::Converter);
            // The controller is free again: the download may call back.
            let wanted = needs_rates(&controller.borrow(), &quotes);
            if wanted {
                quotes.start(&w);
            }
        }
    });
    window.on_open_picker({
        let (weak, controller, quotes) = (window.as_weak(), controller.clone(), quotes.clone());
        move |which| {
            let Some(w) = weak.upgrade() else {
                return;
            };
            let opened = open_picker(&w, &controller.borrow(), which);
            // Currencies without rates have nothing to list: fetch them.
            if !opened && w.get_rates_state() != "loading" {
                quotes.start(&w);
            }
        }
    });
    window.on_choose({
        let (weak, controller, quotes) = (window.as_weak(), controller.clone(), quotes.clone());
        move |id| {
            let Some(w) = weak.upgrade() else {
                return;
            };
            {
                let c = &mut *controller.borrow_mut();
                let (from, to) = c.units();
                match w.get_picker().as_str() {
                    "category" => c.set_category(&id),
                    "from" => c.set_units(&id, &to),
                    "to" => c.set_units(&from, &id),
                    _ => {}
                }
                w.set_picker("".into());
                refresh(&w, c);
            }
            let wanted = needs_rates(&controller.borrow(), &quotes);
            if wanted {
                quotes.start(&w);
            }
        }
    });
    connect!(window, controller, on_swap, |w, c| {
        c.swap_units();
        refresh(&w, c);
    });
    window.on_update_rates({
        let (weak, quotes) = (window.as_weak(), quotes.clone());
        move || {
            if let Some(w) = weak.upgrade() {
                quotes.start(&w);
            }
        }
    });
    window.on_rates_arrived({
        let (weak, controller, quotes) = (window.as_weak(), controller.clone(), quotes.clone());
        move || {
            let Some(w) = weak.upgrade() else {
                return;
            };
            let reply = quotes.mailbox.lock().ok().and_then(|mut slot| slot.take());
            let Some(reply) = reply else {
                return;
            };
            let c = &mut *controller.borrow_mut();
            match reply {
                Ok(rates) => {
                    c.set_rates(rates);
                    w.set_rates_state("".into());
                }
                Err(e) => {
                    eprintln!("atolcalc: no new rates: {e:?}");
                    w.set_rates_state("failed".into());
                }
            }
            refresh(&w, c);
        }
    });
    connect!(window, controller, on_set_base, |w, c, radix| {
        match c.change_base(&w.get_expression(), radix as u8) {
            Ok(converted) => {
                show_settings(&w, &c.settings());
                set_expression(&w, &converted);
                refresh(&w, c);
            }
            // The base stays, so nothing is read differently.
            Err(error) => show(
                &w,
                View {
                    result: String::new(),
                    error: Some(error),
                },
            ),
        }
    });
    connect!(window, controller, on_set_word, |w, c, bits| {
        let signed = c.settings().signed;
        change_word(&w, c, bits as u8, signed);
    });
    connect!(window, controller, on_set_signed, |w, c, signed| {
        let bits = c.settings().word_bits;
        change_word(&w, c, bits, signed);
    });
    connect!(window, controller, on_flip, |w, c, bit| {
        if let Some(expression) = c.flip_bit(&w.get_expression(), bit as u8) {
            set_expression(&w, &expression);
            refresh(&w, c);
        }
    });
    connect!(window, controller, on_clear_history, |w, c| {
        c.clear_history();
        show_history(&w, c);
    });
    connect!(window, controller, on_set_angle, |w, c, i| change_settings(
        &w,
        c,
        |s| {
            s.angle = ANGLES[i.clamp(0, 2) as usize];
        }
    ));
    connect!(
        window,
        controller,
        on_set_digits,
        |w, c, n| change_settings(&w, c, |s| {
            s.digits = n.clamp(1, 50) as u8;
        })
    );
    connect!(window, controller, on_set_notation, |w, c, on| {
        change_settings(&w, c, |s| {
            s.scientific = on;
        })
    });
    connect!(window, controller, on_set_theme, |w, c, i| change_settings(
        &w,
        c,
        |s| {
            s.theme = THEMES[i.clamp(0, 2) as usize];
        }
    ));
    // Opening straight into currencies counts as opening them.
    let wanted = needs_rates(&controller.borrow(), &quotes);
    if wanted {
        window.invoke_update_rates();
    }
}

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()?;
    slint::set_xdg_app_id("atolcalc")?;
    let window = AppWindow::new()?;
    let portuguese = is_portuguese();
    if portuguese && let Err(e) = slint::select_bundled_translation("pt") {
        eprintln!("atolcalc: translation unavailable: {e}");
    }
    let decimal = if portuguese { ',' } else { '.' };
    window.set_decimal(decimal.to_string().into());

    let store = storage::Store::xdg();
    apply_theme(&window, &theme::resolve(store.load_settings().theme));
    let controller = Rc::new(RefCell::new(Controller::new(store, decimal)));

    wire(&window, controller, Rc::new(download_in_background));

    window.run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use i_slint_backend_testing::ElementHandle;
    use slint::platform::{Key, WindowEvent};

    const REPLY: &str = r#"{"base":"EUR","date":"2026-12-08","rates":{"BRL":6.2513,"USD":1.0846}}"#;

    fn app_with(
        dir: &tempfile::TempDir,
        reply: Result<rates::Rates, rates::FetchError>,
    ) -> (AppWindow, Rc<std::cell::Cell<u32>>) {
        i_slint_backend_testing::init_no_event_loop();
        let window = AppWindow::new().unwrap();
        let store = storage::Store::at(dir.path().join("d"), dir.path().join("c"));
        window.set_decimal(",".into());
        let downloads = Rc::new(std::cell::Cell::new(0));
        let counter = downloads.clone();
        let download: Download = Rc::new(move |window, mailbox| {
            counter.set(counter.get() + 1);
            *mailbox.lock().unwrap() = Some(reply.clone());
            window.invoke_rates_arrived();
        });
        let controller = Rc::new(RefCell::new(Controller::new(store, ',')));
        wire(&window, controller, download);
        window.show().unwrap();
        window.invoke_set_cursor(0);
        (window, downloads)
    }

    fn app(dir: &tempfile::TempDir) -> AppWindow {
        app_with(dir, Err(rates::FetchError::Network)).0
    }

    fn key(window: &AppWindow, text: slint::SharedString) {
        let w = window.window();
        w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        w.dispatch_event(WindowEvent::KeyReleased { text });
    }

    fn type_text(window: &AppWindow, text: &str) {
        for c in text.chars() {
            key(window, c.to_string().into());
        }
    }

    fn click(window: &AppWindow, label: &str) {
        ElementHandle::find_by_accessible_label(window, label)
            .next()
            .unwrap_or_else(|| panic!("no key {label}"))
            .invoke_accessible_default_action();
    }

    #[test]
    fn keyboard() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        type_text(&w, "0,1+0,2");
        assert_eq!(w.get_result(), "0,3");
        key(&w, Key::Return.into());
        assert_eq!(w.get_expression(), "0,3");
        // The cursor is at the end, so typing continues from the result.
        type_text(&w, "+10%");
        assert_eq!(w.get_expression(), "0,3+10%");
        assert_eq!(w.get_result(), "0,33");
        key(&w, Key::Escape.into());
        assert_eq!(w.get_expression(), "");
        assert_eq!(w.get_result(), "");
    }

    #[test]
    fn buttons() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        for label in ["2", "0", "0", "+", "1", "0", "%", "7", "⌫", "="] {
            click(&w, label);
        }
        assert_eq!(w.get_expression(), "220");
        click(&w, "÷");
        click(&w, "0");
        click(&w, "=");
        assert_eq!(w.get_error(), "div0");
        assert_eq!(w.get_expression(), "220÷0");
        click(&w, "C");
        assert_eq!(w.get_expression(), "");
        assert_eq!(w.get_error(), "");
    }

    #[test]
    fn panels_history_and_memory() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.set_scientific_open(true);
        click(&w, "sqrt");
        // The window is narrow here, so the pad closed itself.
        assert!(!w.get_scientific_open());
        type_text(&w, "16)");
        w.set_scientific_open(true);
        click(&w, "M+");
        click(&w, "=");
        w.set_scientific_open(true);
        key(&w, Key::Escape.into());
        assert!(!w.get_scientific_open());
        assert_eq!(w.get_expression(), "4");
        key(&w, Key::Escape.into());
        assert_eq!(w.get_expression(), "");
        assert_eq!(slint::Model::row_count(&w.get_history()), 1);
        w.invoke_pick(0);
        w.invoke_pick(0);
        assert_eq!(w.get_expression(), "44");
        w.invoke_press("clear".into());
        w.invoke_memory("MR".into());
        assert_eq!(w.get_expression(), "4");
        w.invoke_clear_history();
        assert_eq!(slint::Model::row_count(&w.get_history()), 0);
        w.invoke_set_angle(1);
        assert_eq!(w.get_angle(), 1);
        w.invoke_set_digits(99);
        assert_eq!(w.get_digits(), 50);
    }

    fn row(w: &AppWindow, index: usize) -> slint::SharedString {
        slint::Model::row_data(&w.get_rows(), index).unwrap()
    }

    #[test]
    fn programmer_mode_by_keyboard() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_mode();
        assert!(w.get_programmer());
        type_text(&w, "255");
        assert_eq!(row(&w, 0), "FF");
        assert_eq!(row(&w, 3), "1111 1111");
        key(&w, Key::Return.into());
        w.invoke_set_base(16);
        assert_eq!(w.get_expression(), "FF");
        assert_eq!(w.get_result(), "FF");
        type_text(&w, "^2");
        assert_eq!(w.get_error(), "syntax");
    }

    #[test]
    fn programmer_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_mode();
        w.invoke_set_base(16);
        for label in ["A", "and", "7", "="] {
            click(&w, label);
        }
        assert_eq!(w.get_expression(), "2");
        click(&w, "AC");
        click(&w, "C");
        assert_eq!(w.get_expression(), "C");
        w.invoke_set_base(2);
        assert_eq!(w.get_expression(), "1100");
        // Digits outside the base do nothing.
        click(&w, "7");
        assert_eq!(w.get_expression(), "1100");
    }

    #[test]
    fn overflow_follows_the_word() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_mode();
        w.invoke_set_word(8);
        type_text(&w, "127+1");
        assert_eq!(row(&w, 1), "-128");
        key(&w, Key::Return.into());
        w.invoke_set_signed(false);
        assert_eq!(w.get_expression(), "128");
        w.invoke_set_word(16);
        type_text(&w, "0");
        // A value on its own is cut to the smaller word.
        w.invoke_set_word(8);
        assert_eq!(w.get_expression(), "0");
        // A literal that does not fit inside a longer expression is an error.
        type_text(&w, "+300");
        assert_eq!(row(&w, 1), "");
        assert_eq!(w.get_error(), "large");
    }

    #[test]
    fn each_mode_keeps_its_expression() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        type_text(&w, "1,5+1");
        w.invoke_toggle_mode();
        assert_eq!(w.get_expression(), "");
        type_text(&w, "3");
        w.invoke_toggle_mode();
        assert_eq!(w.get_expression(), "1,5+1");
        assert_eq!(w.get_result(), "2,5");
        w.invoke_toggle_mode();
        assert_eq!(w.get_expression(), "3");
    }

    #[test]
    fn bit_keypad() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_mode();
        w.invoke_set_word(8);
        w.set_bits_open(true);
        click(&w, "bit 3");
        assert_eq!(w.get_expression(), "8");
        click(&w, "bit 3");
        assert_eq!(w.get_expression(), "0");
        assert!(
            ElementHandle::find_by_accessible_label(&w, "bit 8")
                .next()
                .is_none()
        );
        w.invoke_set_word(64);
        click(&w, "bit 63");
        assert_eq!(row(&w, 1), "-9223372036854775808");
    }

    #[test]
    fn converter_by_keyboard() {
        let dir = tempfile::tempdir().unwrap();
        let (w, downloads) = app_with(&dir, Err(rates::FetchError::Network));
        w.invoke_toggle_converter();
        assert!(w.get_converter());
        w.invoke_open_picker("from".into());
        w.invoke_choose("mi".into());
        w.invoke_open_picker("to".into());
        w.invoke_choose("km".into());
        assert_eq!(w.get_picker(), "");
        type_text(&w, "1");
        assert_eq!(w.get_result(), "1,609344");
        key(&w, Key::Return.into());
        assert_eq!(w.get_expression(), "1");
        assert_eq!(slint::Model::row_count(&w.get_history()), 1);
        // Nothing but currencies touches the network.
        assert_eq!(downloads.get(), 0);
    }

    #[test]
    fn swap_and_category() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_converter();
        type_text(&w, "100");
        click(&w, "Swap units");
        assert_eq!(w.get_from_label(), "mi");
        assert_eq!(w.get_to_label(), "km");
        w.invoke_open_picker("category".into());
        w.invoke_choose("temperature".into());
        assert_eq!(w.get_from_label(), "°C");
        assert_eq!(w.get_result(), "212");
        w.invoke_open_picker("from".into());
        key(&w, Key::Escape.into());
        assert_eq!(w.get_picker(), "");
        assert_eq!(w.get_expression(), "100");
    }

    #[test]
    fn currency_downloads_once_and_shows_date() {
        let dir = tempfile::tempdir().unwrap();
        let (w, downloads) = app_with(&dir, Ok(rates::parse(REPLY).unwrap()));
        w.invoke_toggle_converter();
        w.invoke_open_picker("category".into());
        w.invoke_choose("currency".into());
        type_text(&w, "10");
        assert_eq!(w.get_result(), "10,846");
        assert_eq!(w.get_rates_date(), "08/12/2026");
        assert_eq!(w.get_rates_state(), "");
        w.invoke_toggle_converter();
        w.invoke_toggle_converter();
        assert_eq!(downloads.get(), 1);
        w.invoke_update_rates();
        assert_eq!(downloads.get(), 2);
    }

    #[test]
    fn empty_currency_list_fetches_rates() {
        let dir = tempfile::tempdir().unwrap();
        let (w, downloads) = app_with(&dir, Err(rates::FetchError::Network));
        w.invoke_toggle_converter();
        w.invoke_open_picker("category".into());
        w.invoke_choose("currency".into());
        assert_eq!(downloads.get(), 1);
        w.invoke_open_picker("from".into());
        assert_eq!(downloads.get(), 2);
        assert_eq!(w.get_picker(), "");
    }

    #[test]
    fn negative_history_value_is_wrapped_and_keeps_its_digits() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        type_text(&w, "-1/3");
        key(&w, Key::Return.into());
        w.invoke_press("clear".into());
        type_text(&w, "3");
        w.invoke_pick(0);
        assert_eq!(w.get_expression(), "3(-0,333333333333)");
        assert_eq!(w.get_result(), "-1");
    }

    #[test]
    fn currency_offline() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        w.invoke_toggle_converter();
        w.invoke_open_picker("category".into());
        w.invoke_choose("currency".into());
        type_text(&w, "10");
        assert_eq!(w.get_result(), "");
        assert_eq!(w.get_rates_state(), "failed");
        assert_eq!(w.get_rates_date(), "");
    }

    fn ctrl(w: &AppWindow, letter: &str) {
        let control: slint::SharedString = Key::Control.into();
        w.window().dispatch_event(WindowEvent::KeyPressed {
            text: control.clone(),
        });
        key(w, letter.into());
        w.window()
            .dispatch_event(WindowEvent::KeyReleased { text: control });
    }

    #[test]
    fn units_can_be_chosen_with_the_keyboard_alone() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        ctrl(&w, "u");
        type_text(&w, "100");
        // Category: length is highlighted, temperature is four below.
        ctrl(&w, "k");
        assert_eq!(w.get_picker(), "category");
        assert_eq!(w.get_picker_index(), 0);
        for _ in 0..4 {
            key(&w, Key::DownArrow.into());
        }
        key(&w, Key::Return.into());
        assert_eq!(w.get_picker(), "");
        assert_eq!(w.get_category(), "temperature");
        assert_eq!(w.get_result(), "212");
        // The list opens on the unit already chosen.
        ctrl(&w, "t");
        assert_eq!(w.get_picker_index(), 1);
        key(&w, Key::DownArrow.into());
        key(&w, Key::DownArrow.into());
        key(&w, Key::DownArrow.into());
        assert_eq!(w.get_picker_index(), 2, "stops at the last item");
        key(&w, Key::Return.into());
        assert_eq!(w.get_to_label(), "K");
        ctrl(&w, "f");
        key(&w, Key::UpArrow.into());
        assert_eq!(w.get_picker_index(), 0, "stops at the first item");
        // Typing does not change the value behind the list.
        type_text(&w, "9");
        key(&w, Key::Escape.into());
        assert_eq!(w.get_expression(), "100");
        ctrl(&w, "i");
        assert_eq!(w.get_from_label(), "K");
        assert_eq!(w.get_to_label(), "°C");
    }

    #[test]
    fn converter_shortcuts_do_nothing_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        for letter in ["k", "f", "t", "i"] {
            ctrl(&w, letter);
        }
        assert_eq!(w.get_picker(), "");
    }

    #[test]
    fn settings_has_a_list_of_shortcuts() {
        let dir = tempfile::tempdir().unwrap();
        let w = app(&dir);
        type_text(&w, "1+1");
        ctrl(&w, ",");
        click(&w, "Keyboard shortcuts");
        assert_eq!(w.get_panel(), "help");
        for keys in ["Enter", "Ctrl+C", "Ctrl+P", "Ctrl+U", "Ctrl+K", "Ctrl+I"] {
            assert!(
                ElementHandle::find_by_accessible_label(&w, keys)
                    .next()
                    .is_some(),
                "{keys}"
            );
        }
        click(&w, "Back");
        assert_eq!(w.get_panel(), "settings");
        click(&w, "Keyboard shortcuts");
        key(&w, Key::Escape.into());
        assert_eq!(w.get_panel(), "");
        assert_eq!(w.get_expression(), "1+1");
    }
}

/// Draws the README screenshots without a display: the real window, rendered
/// in memory by Slint's software renderer. Run it with
/// `cargo test -p atolcalc screenshots -- --ignored`; the images go to
/// `assets/screenshots`.
#[cfg(test)]
mod screenshots {
    use super::*;
    use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
    use slint::platform::{Key, WindowEvent};

    fn window(dir: &tempfile::TempDir, palette: theme::Palette) -> AppWindow {
        let window = AppWindow::new().unwrap();
        let store = storage::Store::at(dir.path().join("d"), dir.path().join("c"));
        apply_theme(&window, &palette);
        let controller = Rc::new(RefCell::new(Controller::new(store, '.')));
        // Shots never touch the network.
        let offline: Download = Rc::new(|window, mailbox| {
            *mailbox.lock().unwrap() = Some(Err(rates::FetchError::Network));
            window.invoke_rates_arrived();
        });
        wire(&window, controller, offline);
        window.show().unwrap();
        window
    }

    fn type_text(window: &AppWindow, text: &str) {
        for c in text.chars() {
            let text: slint::SharedString = c.to_string().into();
            let w = window.window();
            w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            w.dispatch_event(WindowEvent::KeyReleased { text });
        }
    }

    fn enter(window: &AppWindow) {
        type_text(window, &slint::SharedString::from(Key::Return));
    }

    fn save(window: &AppWindow, width: f32, height: f32, name: &str) {
        let size = slint::PhysicalSize::new(width as u32, height as u32);
        window.window().set_size(size);
        let shot = window.window().take_snapshot().unwrap();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/screenshots");
        std::fs::create_dir_all(&folder).unwrap();
        let file = std::fs::File::create(folder.join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, shot.width(), shot.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(shot.as_bytes()).unwrap();
    }

    #[test]
    #[ignore = "writes the README screenshots"]
    fn screenshots() {
        slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
            mock_time: true,
            threading: false,
            renderer_name: Some("software".into()),
        })))
        .unwrap();

        // The calculator, with a result shown while typing.
        let dir = tempfile::tempdir().unwrap();
        let w = window(&dir, theme::Palette::dark());
        type_text(&w, "200+10%");
        save(&w, 360., 560., "calculator");

        // Wide window: scientific keys and history side by side.
        let dir = tempfile::tempdir().unwrap();
        let w = window(&dir, theme::Palette::dark());
        for line in ["sqrt(2)", "sin(30)", "0.1+0.2", "r = 5"] {
            type_text(&w, line);
            enter(&w);
            w.invoke_press("clear".into());
        }
        type_text(&w, "pi*r^2");
        w.set_scientific_open(true);
        w.set_panel("history".into());
        save(&w, 900., 600., "scientific");

        // Programmer mode in hexadecimal, with the bit keypad.
        let dir = tempfile::tempdir().unwrap();
        let w = window(&dir, theme::Palette::dark());
        w.invoke_toggle_mode();
        w.invoke_set_word(16);
        w.invoke_set_base(16);
        type_text(&w, "7A and 5F");
        save(&w, 380., 640., "programmer");

        // The converter.
        let dir = tempfile::tempdir().unwrap();
        let w = window(&dir, theme::Palette::dark());
        w.invoke_toggle_converter();
        type_text(&w, "42.195");
        save(&w, 360., 560., "converter");

        // Light theme, with the settings.
        let dir = tempfile::tempdir().unwrap();
        let w = window(&dir, theme::Palette::light());
        w.invoke_set_theme(1);
        type_text(&w, "1/7");
        w.set_panel("settings".into());
        save(&w, 720., 560., "settings-light");

        // The list of shortcuts.
        w.set_panel("help".into());
        save(&w, 720., 560., "shortcuts-light");
    }
}
