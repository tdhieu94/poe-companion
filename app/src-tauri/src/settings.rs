use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_CLIENT_TXT: [&str; 2] = [
    r"C:\Program Files (x86)\Steam\steamapps\common\Path of Exile\logs\Client.txt",
    r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile\logs\Client.txt",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub client_txt: Option<String>,
    pub overlay_x: i32,
    pub overlay_y: i32,
    pub hotkey: String,
    /// pathofexile.com account (Name#1234) for reading taken passives.
    pub account_name: String,
    /// The player's own loot filter file our highlight rules go on top of.
    pub base_filter: Option<String>,
    /// Rewrite poe-companion.filter whenever the build stage changes.
    pub filter_on: bool,
    /// Price an item as soon as it is copied in game (Ctrl+C).
    pub price_on_copy: bool,
    /// League for prices; None = current challenge league.
    pub league: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { client_txt: None, overlay_x: 20, overlay_y: 20, hotkey: "Ctrl+Shift+O".into(), account_name: String::new(), base_filter: None, filter_on: false, price_on_copy: true, league: None }
    }
}

impl Settings {
    /// Missing or unreadable file → defaults.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)
    }
}

/// The user's path when set (even if the file doesn't exist yet), otherwise
/// the first default location that exists, otherwise the first default.
/// Usual install folders on drives C–K (the game is often not on C:).
const INSTALL_DIRS: [&str; 5] = [
    r"Program Files (x86)\Steam\steamapps\common\Path of Exile",
    r"Program Files (x86)\Grinding Gear Games\Path of Exile",
    r"Program Files\Grinding Gear Games\Path of Exile",
    r"SteamLibrary\steamapps\common\Path of Exile",
    r"Games\Path of Exile",
];

pub fn default_client_txt() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = DEFAULT_CLIENT_TXT.iter().map(PathBuf::from).collect();
    for drive in 'C'..='K' {
        for dir in INSTALL_DIRS {
            let p = PathBuf::from(format!(r"{drive}:\{dir}\logs\Client.txt"));
            if !v.contains(&p) {
                v.push(p);
            }
        }
    }
    v
}

pub fn resolve_client_txt(setting: Option<&str>, candidates: &[PathBuf]) -> PathBuf {
    if let Some(s) = setting.map(str::trim).filter(|s| !s.is_empty()) {
        return PathBuf::from(s);
    }
    candidates.iter().find(|p| p.exists()).or(candidates.first()).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_setting_wins() {
        let p = resolve_client_txt(Some(r"D:\Games\PoE\logs\Client.txt"), &[PathBuf::from("/nope")]);
        assert_eq!(p, PathBuf::from(r"D:\Games\PoE\logs\Client.txt"));
    }

    #[test]
    fn blank_setting_ignored() {
        let d = tempfile::tempdir().unwrap();
        let b = d.path().join("b.txt");
        std::fs::write(&b, "").unwrap();
        assert_eq!(resolve_client_txt(Some("  "), &[d.path().join("a.txt"), b.clone()]), b);
    }

    #[test]
    fn first_existing_default() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        std::fs::write(&b, "").unwrap();
        assert_eq!(resolve_client_txt(None, &[a.clone(), b.clone()]), b);
        assert_eq!(resolve_client_txt(None, &[d.path().join("x"), d.path().join("y")]), d.path().join("x"));
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings { client_txt: Some("C:/x".into()), overlay_x: 5, overlay_y: 6, hotkey: "F8".into(), account_name: "a#1".into(), base_filter: Some("x.filter".into()), filter_on: true, price_on_copy: false, league: Some("Covens".into()) };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
        std::fs::write(&p, "{ broken").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        std::fs::write(&p, r#"{"overlay_x": 99}"#).unwrap();
        assert_eq!(Settings::load(&p).overlay_x, 99);
        assert_eq!(Settings::load(&p).hotkey, "Ctrl+Shift+O");
    }

    #[test]
    fn defaults_cover_other_drives() {
        let d = default_client_txt();
        assert_eq!(d[0], PathBuf::from(DEFAULT_CLIENT_TXT[0]));
        assert!(d.contains(&PathBuf::from(r"F:\Program Files (x86)\Grinding Gear Games\Path of Exile\logs\Client.txt")));
        assert!(d.contains(&PathBuf::from(r"D:\SteamLibrary\steamapps\common\Path of Exile\logs\Client.txt")));
    }
}
