//! History and settings on disk, in the XDG directories.

use directories::ProjectDirs;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

const HISTORY: &str = "history.json";
/// Held while the history is read and rewritten, so two windows take turns.
const HISTORY_LOCK: &str = "history.lock";
const SETTINGS: &str = "config.toml";
const MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub expr: String,
    /// Always with "." as decimal point, whatever the language.
    pub result: String,
    /// Programmer entries are integers, written in decimal.
    #[serde(default)]
    pub programmer: bool,
    /// The result with every digit, when it has more than `result` shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AngleSetting {
    #[default]
    Degrees,
    Radians,
    Gradians,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Scientific,
    Programmer,
    Converter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub angle: AngleSetting,
    #[serde(deserialize_with = "clamped_digits")]
    pub digits: u8,
    pub scientific: bool,
    pub theme: ThemeSetting,
    pub mode: Mode,
    /// Converter category, and the units chosen in each one.
    pub category: String,
    pub pairs: BTreeMap<String, (String, String)>,
    /// 2, 8, 10 or 16.
    #[serde(deserialize_with = "valid_base")]
    pub base: u8,
    /// 8, 16, 32 or 64.
    #[serde(deserialize_with = "valid_word")]
    pub word_bits: u8,
    pub signed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            angle: AngleSetting::default(),
            digits: 12,
            scientific: false,
            theme: ThemeSetting::default(),
            mode: Mode::default(),
            category: "length".into(),
            pairs: BTreeMap::new(),
            base: 10,
            word_bits: 64,
            signed: true,
        }
    }
}

fn clamped_digits<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    Ok(i64::deserialize(d)?.clamp(1, 50) as u8)
}

fn one_of<'de, D: Deserializer<'de>>(d: D, valid: &[u8], other: u8) -> Result<u8, D::Error> {
    let value = i64::deserialize(d)?;
    Ok(u8::try_from(value)
        .ok()
        .filter(|v| valid.contains(v))
        .unwrap_or(other))
}

fn valid_base<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    one_of(d, &[2, 8, 10, 16], 10)
}

fn valid_word<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    one_of(d, &[8, 16, 32, 64], 64)
}

pub struct Store {
    data_dir: PathBuf,
    config_dir: PathBuf,
}

/// Writes through a temporary file, so a crash never leaves half a file.
fn write(path: &Path, content: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&temporary, content)?;
    fs::rename(temporary, path)
}

/// A free name for a copy of `path`: "x.bak", else "x.bak.1", "x.bak.2"...
fn backup_path(path: &Path) -> PathBuf {
    (0..)
        .map(|n| {
            let mut name = path.as_os_str().to_owned();
            name.push(if n == 0 {
                ".bak".into()
            } else {
                format!(".bak.{n}")
            });
            PathBuf::from(name)
        })
        .find(|candidate| !candidate.exists())
        .expect("some backup name is free")
}

/// Reads and parses a file; `Ok(None)` when it does not exist. A file that
/// was read but does not parse (or is not UTF-8) is renamed to a new ".bak",
/// so nothing writes over it. A file that could not be read stays as it is.
fn read<T>(path: &Path, parse: impl Fn(&str) -> Option<T>) -> io::Result<Option<T>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let value = String::from_utf8(bytes).ok().and_then(|text| parse(&text));
    if value.is_none() {
        let backup = backup_path(path);
        eprintln!(
            "atolcalc: {} is damaged, kept as {}",
            path.display(),
            backup.display()
        );
        fs::rename(path, backup)?;
    }
    Ok(value)
}

/// Settings from a TOML file. A value that does not fit its setting is left
/// out, so one bad line does not reset the others.
fn parse_settings(text: &str) -> Option<Settings> {
    let table: toml::Table = toml::from_str(text).ok()?;
    let valid: toml::Table = table
        .into_iter()
        .filter(|(key, value)| {
            let alone = toml::Table::from_iter([(key.clone(), value.clone())]);
            let fits = toml::Value::Table(alone).try_into::<Settings>().is_ok();
            if !fits {
                eprintln!("atolcalc: ignoring the setting {key} = {value}");
            }
            fits
        })
        .collect();
    toml::Value::Table(valid).try_into().ok()
}

impl Store {
    pub fn at(data_dir: PathBuf, config_dir: PathBuf) -> Store {
        Store {
            data_dir,
            config_dir,
        }
    }

    pub fn xdg() -> Store {
        match ProjectDirs::from("", "", "atolcalc") {
            Some(d) => Store::at(d.data_dir().into(), d.config_dir().into()),
            // No home directory: keep files next to where we run.
            None => Store::at(".atolcalc".into(), ".atolcalc".into()),
        }
    }

    fn read_history(&self) -> io::Result<Vec<Entry>> {
        let history = read(&self.data_dir.join(HISTORY), |t| {
            serde_json::from_str(t).ok()
        })?;
        Ok(history.unwrap_or_default())
    }

    pub fn load_history(&self) -> Vec<Entry> {
        self.read_history().unwrap_or_else(|e| {
            eprintln!("atolcalc: could not read the history: {e}");
            Vec::new()
        })
    }

    /// Re-reads the file first, under a lock, so two open windows do not
    /// erase each other. An entry equal to the newest one is not repeated.
    /// If the file cannot be read, it is left alone.
    pub fn push_history(&self, entry: Entry) -> io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        let lock = File::create(self.data_dir.join(HISTORY_LOCK))?;
        lock.lock()?;
        let mut history = self.read_history()?;
        if history.first() == Some(&entry) {
            return Ok(());
        }
        history.insert(0, entry);
        history.truncate(MAX_HISTORY);
        write(
            &self.data_dir.join(HISTORY),
            &serde_json::to_string(&history)?,
        )
    }

    pub fn clear_history(&self) -> io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        let lock = File::create(self.data_dir.join(HISTORY_LOCK))?;
        lock.lock()?;
        write(&self.data_dir.join(HISTORY), "[]")
    }

    pub fn load_settings(&self) -> Settings {
        match read(&self.config_dir.join(SETTINGS), parse_settings) {
            Ok(settings) => settings.unwrap_or_default(),
            Err(e) => {
                eprintln!("atolcalc: could not read the settings: {e}");
                Settings::default()
            }
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Never replaces a settings file that exists but cannot be read.
    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        let path = self.config_dir.join(SETTINGS);
        if let Err(e) = File::open(&path)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        let text = toml::to_string(settings).map_err(io::Error::other)?;
        write(&path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn store(dir: &tempfile::TempDir) -> Store {
        Store::at(dir.path().join("data"), dir.path().join("config"))
    }
    fn entry(n: usize) -> Entry {
        Entry {
            expr: format!("{n}+0"),
            result: n.to_string(),
            programmer: false,
            value: None,
        }
    }

    #[test]
    fn history_survives_reload() {
        let dir = tempfile::tempdir().unwrap();
        store(&dir).push_history(entry(1)).unwrap();
        assert_eq!(store(&dir).load_history(), [entry(1)]);
    }

    #[test]
    fn newest_first_and_capped_at_200() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        for n in 0..205 {
            s.push_history(entry(n)).unwrap();
        }
        let h = s.load_history();
        assert_eq!(h.len(), 200);
        assert_eq!(h[0], entry(204));
    }

    #[test]
    fn two_stores_do_not_lose_entries() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (store(&dir), store(&dir));
        a.push_history(entry(1)).unwrap();
        b.push_history(entry(2)).unwrap();
        a.push_history(entry(3)).unwrap();
        assert_eq!(a.load_history(), [entry(3), entry(2), entry(1)]);
        a.clear_history().unwrap();
        assert!(b.load_history().is_empty());
    }

    #[test]
    fn corrupt_history_is_kept_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("data")).unwrap();
        fs::write(dir.path().join("data/history.json"), "{{{").unwrap();
        assert!(store(&dir).load_history().is_empty());
        let bak = fs::read_to_string(dir.path().join("data/history.json.bak")).unwrap();
        assert_eq!(bak, "{{{");
    }

    #[test]
    fn corrupt_settings_fall_back_to_default() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(dir.path().join("config/config.toml"), "{{{").unwrap();
        assert_eq!(store(&dir).load_settings(), Settings::default());
        let bak = fs::read_to_string(dir.path().join("config/config.toml.bak")).unwrap();
        assert_eq!(bak, "{{{");
    }

    #[test]
    fn settings_roundtrip_and_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let changed = Settings {
            angle: AngleSetting::Radians,
            digits: 20,
            scientific: true,
            theme: ThemeSetting::Light,
            ..Settings::default()
        };
        s.save_settings(&changed).unwrap();
        assert_eq!(s.load_settings(), changed);
        fs::write(dir.path().join("config/config.toml"), "digits = 5\n").unwrap();
        assert_eq!(s.load_settings().digits, 5);
        assert_eq!(s.load_settings().angle, AngleSetting::Degrees);
    }

    #[test]
    fn digits_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        fs::create_dir_all(dir.path().join("config")).unwrap();
        for (written, read) in [(200, 50), (0, 1), (-3, 1)] {
            fs::write(
                dir.path().join("config/config.toml"),
                format!("digits = {written}\n"),
            )
            .unwrap();
            assert_eq!(s.load_settings().digits, read);
        }
    }

    #[test]
    fn non_utf8_files_are_kept_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("data")).unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(dir.path().join("data/history.json"), b"[\xe9]").unwrap();
        fs::write(
            dir.path().join("config/config.toml"),
            b"digits = 20 # \xe9\n",
        )
        .unwrap();
        let s = store(&dir);
        s.push_history(entry(1)).unwrap();
        s.load_settings();
        assert_eq!(
            fs::read(dir.path().join("data/history.json.bak")).unwrap(),
            b"[\xe9]"
        );
        assert!(dir.path().join("config/config.toml.bak").exists());
    }

    #[test]
    fn stage_one_files_still_load() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("data")).unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(
            dir.path().join("data/history.json"),
            r#"[{"expr":"1","result":"1"}]"#,
        )
        .unwrap();
        fs::write(dir.path().join("config/config.toml"), "digits = 8\n").unwrap();
        let s = store(&dir);
        assert!(!s.load_history()[0].programmer);
        let settings = s.load_settings();
        assert_eq!((settings.mode, settings.base), (Mode::Scientific, 10));
        assert_eq!((settings.word_bits, settings.signed), (64, true));
    }

    #[test]
    fn invalid_base_and_word_fall_back() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(
            dir.path().join("config/config.toml"),
            "base = 7\nword_bits = 12\n",
        )
        .unwrap();
        let settings = store(&dir).load_settings();
        assert_eq!((settings.base, settings.word_bits), (10, 64));
    }

    #[test]
    fn one_bad_setting_keeps_the_others() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("config")).unwrap();
        fs::write(
            dir.path().join("config/config.toml"),
            "digits = 12.5\ntheme = \"Dark\"\nangle = \"radians\"\nbase = 16\n",
        )
        .unwrap();
        let settings = store(&dir).load_settings();
        assert_eq!(settings.angle, AngleSetting::Radians);
        assert_eq!(settings.base, 16);
        assert_eq!(settings.digits, 12);
        assert_eq!(settings.theme, ThemeSetting::Auto);
        assert!(!dir.path().join("config/config.toml.bak").exists());
    }

    #[test]
    fn every_damaged_file_gets_its_own_bak() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("data")).unwrap();
        for text in ["{{{", "}}}"] {
            fs::write(dir.path().join("data/history.json"), text).unwrap();
            store(&dir).load_history();
        }
        let read = |name: &str| fs::read_to_string(dir.path().join("data").join(name)).unwrap();
        assert_eq!(read("history.json.bak"), "{{{");
        assert_eq!(read("history.json.bak.1"), "}}}");
    }

    #[test]
    fn unreadable_files_are_left_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        s.push_history(entry(1)).unwrap();
        s.save_settings(&Settings::default()).unwrap();
        let locked = fs::Permissions::from_mode(0o000);
        let history = dir.path().join("data/history.json");
        let config = dir.path().join("config/config.toml");
        fs::set_permissions(&history, locked.clone()).unwrap();
        fs::set_permissions(&config, locked).unwrap();
        if fs::read(&history).is_ok() {
            return; // Running as root: permissions do not apply.
        }
        assert!(s.load_history().is_empty());
        assert!(s.push_history(entry(2)).is_err());
        assert_eq!(s.load_settings(), Settings::default());
        assert!(s.save_settings(&Settings::default()).is_err());
        let open = fs::Permissions::from_mode(0o600);
        fs::set_permissions(&history, open.clone()).unwrap();
        fs::set_permissions(&config, open).unwrap();
        assert_eq!(s.load_history(), [entry(1)]);
        assert!(!dir.path().join("data/history.json.bak").exists());
    }

    #[test]
    fn a_repeated_entry_is_kept_once() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        s.push_history(entry(1)).unwrap();
        s.push_history(entry(1)).unwrap();
        s.push_history(entry(2)).unwrap();
        s.push_history(entry(1)).unwrap();
        assert_eq!(s.load_history(), [entry(1), entry(2), entry(1)]);
    }
}
