//! Price check: the player presses Ctrl+C over an item in game (the game
//! copies the item's text), the app sees the new clipboard text and shows the
//! price. Nothing is sent to the game; the app only reads the clipboard.
use crate::AppState;
use market::trade::{item_filters, Filter, RareSearch};
use market::{parse_item, Item, Price, PriceDb};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

pub const FRESH_FOR: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct PriceResult {
    /// Same id when a result is sent again with its trade listings added.
    pub id: u64,
    /// The copied item text, kept so a rare can be searched again.
    pub text: String,
    pub item: Item,
    pub price: Option<Price>,
    pub league: String,
    /// Official trade site search for this item (always offered; the only
    /// way to price rares).
    pub trade_url: String,
    /// Rares: the cheapest similar items for sale on the trade site.
    pub rare: Option<RareResult>,
    /// True while that trade search runs.
    pub rare_pending: bool,
    pub rare_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RareListing {
    pub amount: f64,
    pub currency: String,
    /// Price in chaos, when poe.ninja knows that currency.
    pub chaos: Option<f64>,
    pub seller: String,
    pub indexed: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RareResult {
    pub filters: Vec<Filter>,
    pub listings: Vec<RareListing>,
    pub total: u64,
    pub url: String,
    /// Rough value: the median of the cheapest few listings, in chaos.
    pub estimate: Option<f64>,
}

/// Turns trade listings into chaos prices and a rough estimate (median of
/// the 5 cheapest, so one underpriced bait listing does not set the price).
pub fn rare_result(s: RareSearch, db: &PriceDb) -> RareResult {
    let listings: Vec<RareListing> = s
        .listings
        .into_iter()
        .map(|l| RareListing { chaos: db.chaos_per(&l.currency).map(|c| c * l.amount), amount: l.amount, currency: l.currency, seller: l.seller, indexed: l.indexed })
        .collect();
    let mut first: Vec<f64> = listings.iter().take(5).filter_map(|l| l.chaos).collect();
    first.sort_by(|a, b| a.total_cmp(b));
    let estimate = (!first.is_empty()).then(|| first[first.len() / 2]);
    RareResult { filters: s.filters, listings, total: s.total, url: s.url, estimate }
}

fn is_rare(item: &Item) -> bool {
    item.rarity == "Rare"
}

/// Searches the trade site for a rare with the given filters (None = the
/// app's default choice of stat lines).
pub fn rare_search(state: &AppState, text: &str, filters: Option<Vec<Filter>>) -> Result<RareResult, String> {
    let item = parse_item(text).ok_or("Không đọc được món đồ.")?;
    let db = price_db(state)?;
    let filters = match filters {
        Some(f) => f,
        None => item_filters(text, state.trade.stats()?),
    };
    Ok(rare_result(state.trade.search(&db.league, &item, filters)?, &db))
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

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Quick price (poe.ninja). For rares `rare_pending` is set: the caller then
/// runs `with_rare` for the trade listings.
pub fn check(state: &AppState, text: &str) -> Result<PriceResult, String> {
    let item = parse_item(text).ok_or("Đây không phải nội dung món đồ. Trong game, di chuột lên món đồ rồi bấm Ctrl+C.")?;
    let db = price_db(state)?;
    Ok(PriceResult {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        text: text.to_string(),
        price: db.price(&item),
        trade_url: trade_url(&item, &db.league),
        league: db.league.clone(),
        rare_pending: is_rare(&item),
        rare: None,
        rare_error: None,
        item,
    })
}

/// Adds the trade listings to a rare's result.
pub fn with_rare(state: &AppState, mut r: PriceResult) -> PriceResult {
    if r.rare_pending {
        match rare_search(state, &r.text, None) {
            Ok(x) => {
                r.trade_url = x.url.clone();
                r.rare = Some(x);
            }
            Err(e) => r.rare_error = Some(e),
        }
        r.rare_pending = false;
    }
    r
}

/// True when the text looks like an item copied from the game.
pub fn looks_like_item(text: &str) -> bool {
    text.trim_start().starts_with("Item Class:") && text.contains("Rarity:")
}

/// Watches the clipboard; each newly copied item is priced and shown on the
/// overlay (and in the main window's price page). A copied PoB code is
/// offered as a build (see `ninja`).
pub fn spawn_clipboard_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last = app.clipboard().read_text().unwrap_or_default();
        loop {
            std::thread::sleep(Duration::from_millis(300));
            let state = app.state::<AppState>();
            let Ok(text) = app.clipboard().read_text() else { continue };
            if text == last {
                continue;
            }
            last = text.clone();
            if crate::ninja::looks_like_pob(&text) {
                crate::ninja::on_pob_copied(&app, &text);
                continue;
            }
            if !state.settings.lock().unwrap().price_on_copy || !looks_like_item(&text) {
                continue;
            }
            let _ = app.emit("price-pending", ());
            match check(&state, &text) {
                Ok(r) => {
                    let _ = app.emit("price-check", &r);
                    if let Some(w) = app.get_webview_window("overlay") {
                        let _ = w.show();
                    }
                    if r.rare_pending {
                        // Same id: the UI replaces the card with this one.
                        let _ = app.emit("price-check", with_rare(&state, r));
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
    fn rare_listings_get_chaos_prices_and_a_median_estimate() {
        let mut db = PriceDb::new("Covens");
        db.add_exchange(r#"{"lines":[{"id":"divine","primaryValue":200}],"items":[{"id":"divine","name":"Divine Orb"}]}"#).unwrap();
        let l = |amount: f64, currency: &str| market::trade::Listing { amount, currency: currency.into(), seller: "s".into(), indexed: String::new() };
        let s = RareSearch { filters: vec![], listings: vec![l(1.0, "chaos"), l(30.0, "chaos"), l(0.5, "divine"), l(2.0, "mirror"), l(1.0, "divine")], total: 40, url: "u".into() };
        let r = rare_result(s, &db);
        assert_eq!(r.listings.iter().map(|l| l.chaos).collect::<Vec<_>>(), vec![Some(1.0), Some(30.0), Some(100.0), None, Some(200.0)]);
        // median of 1, 30, 100, 200 (unknown currency skipped)
        assert_eq!(r.estimate, Some(100.0));
    }

    #[test]
    fn only_item_text_triggers_a_check() {
        assert!(looks_like_item("Item Class: Boots\nRarity: Rare\nX\n"));
        assert!(!looks_like_item("some note I copied"));
    }
}
