//! Prices from poe.ninja's public economy API (the only part of poe.ninja
//! meant for other tools). Values are in chaos; divine = chaos / divine price.
use crate::Item;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const NINJA: &str = "https://poe.ninja/poe1/api/economy";
/// Bulk items priced on the currency exchange.
pub const EXCHANGE_TYPES: [&str; 12] = [
    "Currency", "Fragment", "DivinationCard", "Scarab", "Essence", "Fossil", "Resonator", "Oil", "DeliriumOrb", "Omen", "Tattoo", "Artifact",
];
/// Items priced from stash listings.
pub const STASH_TYPES: [&str; 9] = [
    "UniqueWeapon", "UniqueArmour", "UniqueAccessory", "UniqueFlask", "UniqueJewel", "UniqueMap", "UniqueTincture", "SkillGem", "Map",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StashLine {
    name: String,
    chaos_value: f64,
    #[serde(default)]
    links: Option<u8>,
    #[serde(default)]
    gem_level: Option<u8>,
    #[serde(default)]
    gem_quality: Option<u8>,
    #[serde(default)]
    corrupted: Option<bool>,
    #[serde(default)]
    map_tier: Option<u8>,
    #[serde(default)]
    listing_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Price {
    /// One item, in chaos.
    pub chaos: f64,
    /// One item, in divine orbs (0 when the divine price is unknown).
    pub divine: f64,
    /// The whole stack, in chaos.
    pub total_chaos: f64,
    pub listings: Option<u32>,
    /// What was matched, e.g. "Arc of Surging lv 20 q20".
    pub matched: String,
}

#[derive(Default)]
pub struct PriceDb {
    pub league: String,
    stash: HashMap<&'static str, Vec<StashLine>>,
    exchange: HashMap<String, f64>,
    /// Exchange price by poe.ninja id ("divine", "exalted"), which matches
    /// the currency ids the trade site uses in listings.
    by_id: HashMap<String, f64>,
}

impl PriceDb {
    pub fn new(league: &str) -> Self {
        Self { league: league.to_string(), ..Default::default() }
    }

    pub fn add_stash(&mut self, kind: &'static str, json: &str) -> Result<usize, String> {
        #[derive(Deserialize)]
        struct Resp {
            lines: Vec<StashLine>,
        }
        let r: Resp = serde_json::from_str(json).map_err(|e| format!("{kind}: {e}"))?;
        let n = r.lines.len();
        self.stash.entry(kind).or_default().extend(r.lines);
        Ok(n)
    }

    pub fn add_exchange(&mut self, json: &str) -> Result<usize, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Line {
            id: String,
            primary_value: f64,
        }
        #[derive(Deserialize)]
        struct Named {
            id: String,
            name: String,
        }
        #[derive(Deserialize)]
        struct Resp {
            lines: Vec<Line>,
            #[serde(default)]
            items: Vec<Named>,
        }
        let r: Resp = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let names: HashMap<&str, &str> = r.items.iter().map(|i| (i.id.as_str(), i.name.as_str())).collect();
        for l in &r.lines {
            let name = names.get(l.id.as_str()).copied().unwrap_or(l.id.as_str());
            self.exchange.insert(name.to_lowercase(), l.primary_value);
            self.by_id.insert(l.id.clone(), l.primary_value);
        }
        Ok(r.lines.len())
    }

    fn lines<'a>(&'a self, kinds: &[&str], name: &str) -> Vec<&'a StashLine> {
        kinds.iter().filter_map(|k| self.stash.get(*k)).flatten().filter(|l| l.name.eq_ignore_ascii_case(name)).collect()
    }

    /// Chaos value of one unit of a trade-site currency id ("chaos" = 1).
    pub fn chaos_per(&self, currency_id: &str) -> Option<f64> {
        if currency_id == "chaos" {
            return Some(1.0);
        }
        self.by_id.get(currency_id).copied()
    }

    fn divine(&self) -> Option<f64> {
        self.exchange.get("divine orb").copied().filter(|v| *v > 0.0)
    }

    fn make(&self, chaos: f64, item: &Item, listings: Option<u32>, matched: String) -> Price {
        let n = item.stack.unwrap_or(1).max(1) as f64;
        Price { chaos, divine: self.divine().map(|d| chaos / d).unwrap_or(0.0), total_chaos: chaos * n, listings, matched }
    }

    /// The price of `item`, or None when poe.ninja has no price for it
    /// (rares and magic items are never priced here).
    pub fn price(&self, item: &Item) -> Option<Price> {
        let lines = |kinds: &[&str]| self.lines(kinds, &item.name);
        match item.rarity.as_str() {
            "Unique" | "Relic" => {
                let all = lines(&["UniqueWeapon", "UniqueArmour", "UniqueAccessory", "UniqueFlask", "UniqueJewel", "UniqueMap", "UniqueTincture"]);
                let want = if item.links >= 5 { item.links } else { 0 };
                let same: Vec<_> = all.iter().filter(|l| l.links.unwrap_or(0) == want).collect();
                let pick = if same.is_empty() { all.iter().collect() } else { same };
                let l = pick.into_iter().max_by_key(|l| l.listing_count.unwrap_or(0))?;
                let links = if want >= 5 { format!(" {want}L") } else { String::new() };
                Some(self.make(l.chaos_value, item, l.listing_count, format!("{}{links}", l.name)))
            }
            "Gem" => {
                let all = lines(&["SkillGem"]);
                let level = item.gem_level.unwrap_or(1) as i32;
                let q = item.quality as i32;
                let same_corrupt: Vec<_> = all.iter().filter(|l| l.corrupted.unwrap_or(false) == item.corrupted).collect();
                let pool = if same_corrupt.is_empty() { all.iter().collect() } else { same_corrupt };
                // Never price a gem as a better one than it is: prefer lines at or below its level and quality.
                let cost = |l: &&&StashLine| {
                    let dl = level - l.gem_level.unwrap_or(1) as i32;
                    let dq = q - l.gem_quality.unwrap_or(0) as i32;
                    (if dl < 0 || dq < 0 { 1000 } else { 0 }) + dl.abs() * 10 + dq.abs()
                };
                let l = pool.into_iter().min_by_key(cost)?;
                let what = format!("{} lv {} q{}{}", l.name, l.gem_level.unwrap_or(1), l.gem_quality.unwrap_or(0), if l.corrupted.unwrap_or(false) { " (corrupted)" } else { "" });
                Some(self.make(l.chaos_value, item, l.listing_count, what))
            }
            _ if item.class == "Maps" => {
                let l = lines(&["Map"]).into_iter().filter(|l| item.map_tier.is_none() || l.map_tier == item.map_tier).max_by_key(|l| l.listing_count.unwrap_or(0))?;
                Some(self.make(l.chaos_value, item, l.listing_count, l.name.clone()))
            }
            "Rare" | "Magic" | "Normal" => None,
            _ => {
                let chaos = *self.exchange.get(&item.name.to_lowercase())?;
                Some(self.make(chaos, item, None, item.name.clone()))
            }
        }
    }
}

/// The current challenge league from poe.ninja's league list: the first one
/// that is not Standard, Hardcore, Ruthless or SSF.
pub fn pick_league(json: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct L {
        id: String,
    }
    let ls: Vec<L> = serde_json::from_str(json).ok()?;
    ls.into_iter()
        .map(|l| l.id)
        .find(|id| !["Standard", "Hardcore", "Ruthless", "SSF"].iter().any(|bad| id.contains(bad)))
}

fn get(url: &str) -> Result<String, String> {
    ureq::get(url)
        .set("User-Agent", "poe-companion/0.2 (personal desktop tool)")
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|e| e.to_string())?
        .into_string()
        .map_err(|e| e.to_string())
}

/// Downloads every price list for `league` (None = current challenge league).
/// About 20 small requests; callers keep the result for 15 minutes.
pub fn fetch(league: Option<&str>) -> Result<PriceDb, String> {
    let league = match league.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => l.to_string(),
        None => pick_league(&get(&format!("{NINJA}/leagues"))?).ok_or("poe.ninja không có league nào")?,
    };
    let enc = league.replace(' ', "%20");
    let mut db = PriceDb::new(&league);
    for t in EXCHANGE_TYPES {
        if let Ok(body) = get(&format!("{NINJA}/exchange/current/overview?league={enc}&type={t}")) {
            let _ = db.add_exchange(&body);
        }
    }
    for t in STASH_TYPES {
        if let Ok(body) = get(&format!("{NINJA}/stash/current/item/overview?league={enc}&type={t}")) {
            let _ = db.add_stash(t, &body);
        }
    }
    if db.exchange.is_empty() && db.stash.is_empty() {
        return Err("Không tải được bảng giá từ poe.ninja".into());
    }
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_item;

    fn db() -> PriceDb {
        let mut db = PriceDb::new("Covens");
        db.add_exchange(r#"{"core":{},"lines":[{"id":"chaos","primaryValue":1},{"id":"divine","primaryValue":200},{"id":"the-doctor","primaryValue":5000}],
            "items":[{"id":"chaos","name":"Chaos Orb"},{"id":"divine","name":"Divine Orb"},{"id":"the-doctor","name":"The Doctor"}]}"#).unwrap();
        db.add_stash("UniqueArmour", r#"{"lines":[
            {"name":"Tabula Rasa","baseType":"Simple Robe","chaosValue":10,"listingCount":300},
            {"name":"Tabula Rasa","baseType":"Simple Robe","chaosValue":12,"links":6,"listingCount":50}]}"#).unwrap();
        db.add_stash("SkillGem", r#"{"lines":[
            {"name":"Arc of Surging","chaosValue":5,"gemLevel":1,"gemQuality":0},
            {"name":"Arc of Surging","chaosValue":40,"gemLevel":20,"gemQuality":0},
            {"name":"Arc of Surging","chaosValue":100,"gemLevel":20,"gemQuality":20},
            {"name":"Arc of Surging","chaosValue":300,"gemLevel":21,"gemQuality":20,"corrupted":true}]}"#).unwrap();
        db
    }

    fn item(text: &str) -> Item {
        parse_item(text).unwrap()
    }

    #[test]
    fn currency_priced_per_item_and_stack_with_divine() {
        let p = db().price(&item("Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 7/20\n")).unwrap();
        assert_eq!((p.chaos, p.total_chaos), (1.0, 7.0));
        let d = db().price(&item("Item Class: Divination Cards\nRarity: Divination Card\nThe Doctor\n--------\nStack Size: 1/8\n")).unwrap();
        assert_eq!(d.divine, 25.0);
        assert_eq!((db().chaos_per("divine"), db().chaos_per("chaos"), db().chaos_per("mirror")), (Some(200.0), Some(1.0), None));
    }

    #[test]
    fn unique_uses_six_link_line_only_when_six_linked() {
        let six = db().price(&item("Item Class: Body Armours\nRarity: Unique\nTabula Rasa\nSimple Robe\n--------\nSockets: W-W-W-W-W-W\n")).unwrap();
        assert_eq!((six.chaos, six.matched.as_str()), (12.0, "Tabula Rasa 6L"));
        let four = db().price(&item("Item Class: Body Armours\nRarity: Unique\nTabula Rasa\nSimple Robe\n--------\nSockets: W-W W-W\n")).unwrap();
        assert_eq!(four.chaos, 10.0);
    }

    #[test]
    fn gem_never_priced_above_its_level_and_quality() {
        let g = |lvl: u8, q: u8| format!("Item Class: Skill Gems\nRarity: Gem\nArc of Surging\n--------\nLevel: {lvl}\nQuality: +{q}% (augmented)\n");
        assert_eq!(db().price(&item(&g(20, 20))).unwrap().chaos, 100.0);
        assert_eq!(db().price(&item(&g(20, 5))).unwrap().chaos, 40.0);
        assert_eq!(db().price(&item(&g(12, 0))).unwrap().chaos, 5.0);
    }

    #[test]
    fn rares_and_unknown_items_have_no_price() {
        assert!(db().price(&item("Item Class: Boots\nRarity: Rare\nGale Track\nTwo-Toned Boots\n")).is_none());
        assert!(db().price(&item("Item Class: Stackable Currency\nRarity: Currency\nMade Up Orb\n")).is_none());
    }

    #[test]
    fn league_skips_standard_and_hardcore() {
        let j = r#"[{"id":"Hardcore Covens","name":"x"},{"id":"Covens","name":"Covens"},{"id":"Standard","name":"Standard"}]"#;
        assert_eq!(pick_league(j).as_deref(), Some("Covens"));
    }
}
