//! Price check: the player presses Ctrl+C over an item in game (the game
//! copies the item's text), the app sees the new clipboard text and shows the
//! price. Nothing is sent to the game; the app only reads the clipboard.
use crate::AppState;
use market::{parse_item, Item, Price, PriceDb};
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

pub const FRESH_FOR: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct PriceResult {
    pub item: Item,
    pub price: Option<Price>,
    pub league: String,
    /// Official trade site search for this item (always offered; the only
    /// way to price rares).
    pub trade_url: String,
}

/// Official trade site search for the item: by name and base for uniques,
/// by base type for rares and normal items, by name otherwise.
pub fn trade_url(item: &Item, league: &str) -> String {
    let mut q = serde_json::Map::new();
    match item.rarity.as_str() {
        "Unique" | "Relic" => {
            q.insert("name".into(), item.name.clone().into());
            if !item.base.is_empty() {
                q.insert("type".into(), item.base.clone().into());
            }
        }
        "Rare" | "Normal" if !item.base.is_empty() => {
            q.insert("type".into(), item.base.clone().into());
        }
        _ => {
            q.insert("type".into(), item.name.clone().into());
        }
    }
    q.insert("status".into(), serde_json::json!({ "option": "online" }));
    let json = serde_json::json!({ "query": q }).to_string();
    format!("https://www.pathofexile.com/trade/search/{}?q={}", encode(league), encode(&json))
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The cached price lists, downloaded again when older than 15 minutes.
/// The download runs without holding any lock.
pub fn price_db(state: &AppState) -> Result<Arc<PriceDb>, String> {
    if let Some((at, db)) = state.prices.lock().unwrap().as_ref() {
        if at.elapsed() < FRESH_FOR {
            return Ok(db.clone());
        }
    }
    let league = state.settings.lock().unwrap().league.clone();
    let db = Arc::new(market::prices::fetch(league.as_deref())?);
    *state.prices.lock().unwrap() = Some((Instant::now(), db.clone()));
    Ok(db)
}

pub fn check(state: &AppState, text: &str) -> Result<PriceResult, String> {
    let item = parse_item(text).ok_or("Đây không phải nội dung món đồ. Trong game, di chuột lên món đồ rồi bấm Ctrl+C.")?;
    let db = price_db(state)?;
    Ok(PriceResult { price: db.price(&item), trade_url: trade_url(&item, &db.league), league: db.league.clone(), item })
}

/// True when the text looks like an item copied from the game.
pub fn looks_like_item(text: &str) -> bool {
    text.trim_start().starts_with("Item Class:") && text.contains("Rarity:")
}

/// Watches the clipboard; each newly copied item is priced and shown on the
/// overlay (and in the main window's price page).
pub fn spawn_clipboard_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = app.clipboard().read_text().unwrap_or_default();
        loop {
            std::thread::sleep(Duration::from_millis(300));
            let state = app.state::<AppState>();
            if !state.settings.lock().unwrap().price_on_copy {
                continue;
            }
            let Ok(text) = app.clipboard().read_text() else { continue };
            if text == last {
                continue;
            }
            last = text.clone();
            if !looks_like_item(&text) {
                continue;
            }
            let _ = app.emit("price-pending", ());
            match check(&state, &text) {
                Ok(r) => {
                    let _ = app.emit("price-check", r);
                    if let Some(w) = app.get_webview_window("overlay") {
                        let _ = w.show();
                    }
                }
                Err(e) => {
                    let _ = app.emit("price-error", e);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_url_for_unique_searches_name_and_base() {
        let item = parse_item("Item Class: Body Armours\nRarity: Unique\nTabula Rasa\nSimple Robe\n").unwrap();
        let u = trade_url(&item, "Covens");
        assert!(u.starts_with("https://www.pathofexile.com/trade/search/Covens?q="), "{u}");
        assert!(u.contains("Tabula%20Rasa") && u.contains("Simple%20Robe") && u.contains("online"), "{u}");
    }

    #[test]
    fn trade_url_for_rare_searches_base_only() {
        let item = parse_item("Item Class: Boots\nRarity: Rare\nGale Track\nTwo-Toned Boots\n").unwrap();
        let u = trade_url(&item, "Hardcore Covens");
        assert!(u.contains("/Hardcore%20Covens?q=") && u.contains("Two-Toned%20Boots") && !u.contains("Gale"), "{u}");
    }

    #[test]
    fn only_item_text_triggers_a_check() {
        assert!(looks_like_item("Item Class: Boots\nRarity: Rare\nX\n"));
        assert!(!looks_like_item("some note I copied"));
    }
}
