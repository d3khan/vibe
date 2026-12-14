//! Theme system (plan Section 7): royal blue brand theme with light/dark modes.
//! Persisted choice is `light` | `dark` | `system` (mirrors `user_settings.theme`
//! on the server; the local file is the offline cache read before login).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const ROYAL_BLUE: &str = "#4169E1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::System => "system",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            "system" => Some(ThemeMode::System),
            _ => None,
        }
    }
}

/// RGB colors. `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub primary: u32,
    pub on_primary: u32,
    pub bg: u32,
    pub fg: u32,
    pub surface: u32,
    pub surface_2: u32,
    pub border: u32,
}

pub fn hex(c: u32) -> String {
    format!("#{:06X}", c)
}

impl Palette {
    /// Royal blue + white (plan: light mode = royal blue + white).
    pub fn light() -> Self {
        Self {
            primary: 0x4169E1,
            on_primary: 0xFFFFFF,
            bg: 0xFFFFFF,
            fg: 0x000000,
            surface: 0xF2F2F7,
            surface_2: 0xE5E5EE,
            border: 0xD0D0DA,
        }
    }

    /// Royal blue + black (plan: dark mode = royal blue + black).
    pub fn dark() -> Self {
        Self {
            primary: 0x4169E1,
            on_primary: 0xFFFFFF,
            bg: 0x000000,
            fg: 0xFFFFFF,
            surface: 0x0D0D12,
            surface_2: 0x16161E,
            border: 0x26262F,
        }
    }
}

/// Loads/persists the theme choice in a small text file (offline cache of
/// `user_settings.theme`). The server copy wins after login; this one applies
/// instantly at startup and on the login screen.
pub struct ThemeProvider {
    mode: ThemeMode,
    path: PathBuf,
}

impl ThemeProvider {
    pub fn new(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let mode = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| ThemeMode::parse(s.trim()))
            .unwrap_or_default();
        Self { mode, path }
    }

    pub fn mode(&self) -> ThemeMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&self.path, mode.as_str());
    }

    /// Resolve `system` against the OS setting; everything else is explicit.
    pub fn resolve(&self, system_dark: bool) -> Palette {
        match self.mode {
            ThemeMode::Light => Palette::light(),
            ThemeMode::Dark => Palette::dark(),
            ThemeMode::System => {
                if system_dark {
                    Palette::dark()
                } else {
                    Palette::light()
                }
            }
        }
    }

    /// `(primary, bg, fg, surface, surface2, border)` as hex strings for Slint.
    pub fn hex_palette(&self, system_dark: bool) -> [String; 6] {
        let p = self.resolve(system_dark);
        [
            hex(p.primary),
            hex(p.bg),
            hex(p.fg),
            hex(p.surface),
            hex(p.surface_2),
            hex(p.border),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_roundtrip() {
        assert_eq!(ThemeMode::parse("dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::parse("LIGHT"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("system"), Some(ThemeMode::System));
        assert_eq!(ThemeMode::parse("blue"), None);
        assert_eq!(ThemeMode::Dark.as_str(), "dark");
    }

    #[test]
    fn resolve_and_persist() {
        let path =
            std::env::temp_dir().join(format!("vibe-theme-test-{}.txt", uuid::Uuid::new_v4()));
        let mut tp = ThemeProvider::new(&path);
        assert_eq!(tp.mode(), ThemeMode::System);
        tp.set_mode(ThemeMode::Dark);
        assert_eq!(tp.resolve(false), Palette::dark());
        assert_eq!(tp.resolve(true), Palette::dark());
        tp.set_mode(ThemeMode::Light);
        assert_eq!(tp.resolve(true), Palette::light());
        let reloaded = ThemeProvider::new(&path);
        assert_eq!(reloaded.mode(), ThemeMode::Light);
        let hexes = reloaded.hex_palette(false);
        assert_eq!(hexes[0], "#4169E1");
        assert_eq!(hexes[1], "#FFFFFF");
        let _ = std::fs::remove_file(&path);
    }
}
