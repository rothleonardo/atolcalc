//! Colors: from the Atol shell when present, otherwise our own.

use crate::storage::ThemeSetting;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub surface_container: Rgb,
    pub foreground: Rgb,
    pub foreground_muted: Rgb,
    pub primary: Rgb,
    pub on_accent: Rgb,
    pub error: Rgb,
}

const fn hex(v: u32) -> Rgb {
    Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    pub fn dark() -> Palette {
        Palette {
            background: hex(0x121010),
            surface: hex(0x1A1614),
            surface_container: hex(0x221D1B),
            foreground: hex(0xF2ECE8),
            foreground_muted: hex(0xA89F9A),
            primary: hex(0x91D5AD),
            on_accent: hex(0x2A140A),
            error: hex(0xF2766B),
        }
    }

    pub fn light() -> Palette {
        Palette {
            background: hex(0xFAF7F5),
            surface: hex(0xFFFFFF),
            surface_container: hex(0xEEE9E6),
            foreground: hex(0x1F1A18),
            foreground_muted: hex(0x6E6460),
            primary: hex(0x2F7D5B),
            on_accent: hex(0xFFFFFF),
            error: hex(0xB3261E),
        }
    }
}

fn color(root: &Value, group: &str, name: &str) -> Option<Rgb> {
    let digits = root.get(group)?.get(name)?.as_str()?.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(hex)
}

/// The Atol palette file; `None` for any other shape.
pub fn from_matugen(json: &str) -> Option<Palette> {
    let v: Value = serde_json::from_str(json).ok()?;
    Some(Palette {
        background: color(&v, "surfaces", "background")?,
        surface: color(&v, "surfaces", "surface")?,
        surface_container: color(&v, "surfaces", "surface_container")?,
        foreground: color(&v, "text", "foreground")?,
        foreground_muted: color(&v, "text", "foreground_muted")?,
        primary: color(&v, "accents", "primary")?,
        on_accent: color(&v, "text", "on_accent")?,
        error: color(&v, "semantic_ansi", "red")?,
    })
}

fn cache_file() -> Option<PathBuf> {
    let base = directories::BaseDirs::new()?;
    Some(base.cache_dir().join("matugen/colors.json"))
}

pub fn resolve(setting: ThemeSetting) -> Palette {
    match setting {
        ThemeSetting::Light => Palette::light(),
        ThemeSetting::Dark => Palette::dark(),
        ThemeSetting::Auto => cache_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|t| from_matugen(&t))
            .unwrap_or_else(Palette::dark),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ATOL: &str = r##"{
      "name": "Atol Dark",
      "surfaces": {"background": "#121010", "surface": "#1A1614", "surface_container": "#221D1B"},
      "text": {"foreground": "#F2ECE8", "foreground_muted": "#A89F9A", "on_accent": "#2A140A"},
      "accents": {"primary": "#91d5ad"},
      "semantic_ansi": {"red": "#F2766B"}
    }"##;

    #[test]
    fn reads_atol_palette() {
        let p = from_matugen(ATOL).unwrap();
        assert_eq!(p.primary, Rgb(0x91, 0xd5, 0xad));
        assert_eq!(p.background, Rgb(0x12, 0x10, 0x10));
        assert_eq!(p.error, Rgb(0xf2, 0x76, 0x6b));
    }

    #[test]
    fn foreign_format_is_none() {
        assert_eq!(from_matugen(r#"{"colors":{}}"#), None);
        assert_eq!(from_matugen("lixo"), None);
        assert_eq!(from_matugen(&ATOL.replace("#91d5ad", "#zz")), None);
        assert_eq!(from_matugen(&ATOL.replace("#91d5ad", "#é1234")), None);
    }

    #[test]
    fn explicit_themes_ignore_the_cache() {
        assert_eq!(resolve(ThemeSetting::Light), Palette::light());
        assert_eq!(resolve(ThemeSetting::Dark), Palette::dark());
    }
}
