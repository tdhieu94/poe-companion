//! Prices rares on the official trade site: the item's stat lines become
//! search filters (like the trade site's own "search with these mods"), the
//! search returns the cheapest similar items listed for sale.
use crate::Item;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const TRADE: &str = "https://www.pathofexile.com/api/trade";

/// One searchable stat line of the item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    /// Trade stat id, e.g. "explicit.stat_3299347043" or "pseudo.pseudo_total_life".
    pub id: String,
    /// Line as shown, e.g. "+73 to maximum Life".
    pub text: String,
    /// The item's value for it (average of "Adds # to #").
    pub value: Option<f64>,
    /// Search minimum; by default 90% of the value, rounded down.
    pub min: Option<f64>,
    pub enabled: bool,
}

/// Stat texts the trade site knows, by template ("+# to maximum Life").
pub struct StatDb {
    by_text: HashMap<String, Vec<(String, String)>>,
}

impl StatDb {
    /// From GET /api/trade/data/stats.
    pub fn from_json(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Entry {
            id: String,
            text: String,
            #[serde(rename = "type")]
            kind: String,
        }
        #[derive(Deserialize)]
        struct Group {
            entries: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Resp {
            result: Vec<Group>,
        }
        let r: Resp = serde_json::from_str(json).map_err(|e| format!("trade stats: {e}"))?;
        let mut by_text: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for e in r.result.into_iter().flat_map(|g| g.entries) {
            by_text.entry(e.text).or_default().push((e.kind, e.id));
        }
        Ok(Self { by_text })
    }

    fn find(&self, template: &str, kind: &str) -> Option<&str> {
        self.by_text.get(template)?.iter().find(|(k, _)| k == kind).map(|(_, id)| id.as_str())
    }
}

/// "+73 to maximum Life" → ("+# to maximum Life", [73]).
pub fn template(line: &str) -> (String, Vec<f64>) {
    let (mut out, mut values, mut num) = (String::new(), Vec::new(), String::new());
    let flush = |out: &mut String, values: &mut Vec<f64>, num: &mut String| {
        if !num.is_empty() {
            values.push(num.parse().unwrap_or(0.0));
            out.push('#');
            num.clear();
        }
    };
    let chars: Vec<char> = line.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let decimal_point = c == '.' && !num.is_empty() && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if c.is_ascii_digit() || decimal_point {
            num.push(c);
        } else {
            flush(&mut out, &mut values, &mut num);
            out.push(c);
        }
    }
    flush(&mut out, &mut values, &mut num);
    (out, values)
}

const KINDS: [(&str, &str); 4] = [(" (implicit)", "implicit"), (" (crafted)", "crafted"), (" (enchant)", "enchant"), (" (fractured)", "explicit")];

/// Lines worth searching by default (besides the pseudo totals).
const KEY_STATS: [&str; 12] = [
    "Movement Speed", "to Level of all", "increased Spell Damage", "increased Physical Damage", "Critical Strike Multiplier",
    "to maximum Energy Shield", "increased Energy Shield", "increased Attack Speed", "increased Cast Speed", "Adds # to #",
    "to Chaos Resistance", "increased Elemental Damage with Attack Skills",
];

fn res_weight(t: &str) -> f64 {
    match t {
        "+#% to all Elemental Resistances" => 3.0,
        "+#% to Fire Resistance" | "+#% to Cold Resistance" | "+#% to Lightning Resistance" => 1.0,
        "+#% to Fire and Cold Resistances" | "+#% to Fire and Lightning Resistances" | "+#% to Cold and Lightning Resistances" => 2.0,
        _ => 0.0,
    }
}

fn life_weight(t: &str) -> f64 {
    match t {
        "+# to maximum Life" => 1.0,
        "+# to Strength" | "+# to all Attributes" | "+# to Strength and Dexterity" | "+# to Strength and Intelligence" => 0.5,
        _ => 0.0,
    }
}

/// The item's stat lines that the trade site can search, plus pseudo totals
/// (life, elemental resistances), with the important ones turned on.
pub fn item_filters(text: &str, stats: &StatDb) -> Vec<Filter> {
    let body = text.lines().map(str::trim).skip_while(|l| !l.starts_with("--------"));
    let (mut life, mut res) = (0.0, 0.0);
    let mut lines = Vec::new();
    for line in body.filter(|l| !l.is_empty() && !l.starts_with("--------")) {
        let (base, kind) = KINDS.iter().find_map(|(suf, k)| line.strip_suffix(suf).map(|b| (b, *k))).unwrap_or((line, "explicit"));
        let (t, values) = template(base);
        let Some(id) = stats.find(&t, kind).or_else(|| stats.find(&format!("{t} (Local)"), kind)) else { continue };
        let value = (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64);
        let v = value.unwrap_or(0.0);
        life += v * life_weight(&t);
        res += v * res_weight(&t);
        let folded = res_weight(&t) > 0.0 || t == "+# to maximum Life";
        let key = KEY_STATS.iter().any(|k| t.contains(k));
        lines.push(Filter {
            id: id.to_string(),
            text: line.to_string(),
            value,
            min: value.filter(|v| *v > 0.0).map(|v| (v * 0.9).floor()),
            enabled: key && !folded,
        });
    }
    let mut out = Vec::new();
    for (total, tmpl, label) in [
        (life, "+# total maximum Life", format!("+{} tổng Life", life.floor())),
        (res, "+#% total Elemental Resistance", format!("+{}% tổng kháng nguyên tố", res.floor())),
    ] {
        if total > 0.0 {
            if let Some(id) = stats.find(tmpl, "pseudo") {
                let v = total.floor();
                out.push(Filter { id: id.to_string(), text: label, value: Some(v), min: Some((v * 0.9).floor()), enabled: true });
            }
        }
    }
    out.extend(lines);
    out
}

/// Search body for POST /api/trade/search/{league}: same base type (rares)
/// or name (uniques), online sellers, cheapest first, enabled filters only.
pub fn search_query(item: &Item, filters: &[Filter]) -> Value {
    let stats: Vec<Value> = filters
        .iter()
        .filter(|f| f.enabled)
        .map(|f| {
            let value = match f.min {
                Some(m) => json!({ "min": m }),
                None => json!({}),
            };
            json!({ "id": f.id, "value": value, "disabled": false })
        })
        .collect();
    let unique = matches!(item.rarity.as_str(), "Unique" | "Relic");
    let mut query = json!({
        "status": { "option": "online" },
        "stats": [{ "type": "and", "filters": stats }],
        "filters": { "type_filters": { "filters": { "rarity": { "option": if unique { "unique" } else { "nonunique" } } } } },
    });
    let base = if item.base.is_empty() { &item.name } else { &item.base };
    query["type"] = json!(base);
    if unique {
        query["name"] = json!(item.name);
    }
    json!({ "query": query, "sort": { "price": "asc" } })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Listing {
    pub amount: f64,
    pub currency: String,
    pub seller: String,
    /// When it was listed (ISO time).
    pub indexed: String,
}

/// Listings from GET /api/trade/fetch/{ids}?query={id}.
pub fn parse_listings(json: &str) -> Result<Vec<Listing>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let items = v["result"].as_array().ok_or("trade: no result")?;
    Ok(items
        .iter()
        .filter_map(|r| {
            let l = &r["listing"];
            let p = &l["price"];
            Some(Listing {
                amount: p["amount"].as_f64()?,
                currency: p["currency"].as_str()?.to_string(),
                seller: l["account"]["name"].as_str().unwrap_or("").to_string(),
                indexed: l["indexed"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect())
}

/// Keeps requests under the trade site's limits. The site sends its rules
/// as "hits:period:penalty,…" (X-Rate-Limit-Ip); we never exceed any rule.
#[derive(Default)]
pub struct RateLimiter {
    rules: Vec<(usize, Duration)>,
    sent: Vec<Instant>,
}

impl RateLimiter {
    /// Updates the rules from a response's X-Rate-Limit-Ip header.
    pub fn set_rules(&mut self, header: &str) {
        let rules: Vec<(usize, Duration)> = header
            .split(',')
            .filter_map(|r| {
                let mut p = r.trim().split(':');
                let hits = p.next()?.parse().ok()?;
                let period = p.next()?.parse().ok()?;
                Some((hits, Duration::from_secs(period)))
            })
            .collect();
        if !rules.is_empty() {
            self.rules = rules;
        }
    }

    /// How long to wait before the next request may be sent at `now`.
    pub fn wait(&self, now: Instant) -> Duration {
        // Until the site has told us its rules, stay at one request per 2 s.
        let default = [(1, Duration::from_secs(2))];
        let rules: &[(usize, Duration)] = if self.rules.is_empty() { &default } else { &self.rules };
        rules
            .iter()
            .filter_map(|&(hits, period)| {
                let recent: Vec<&Instant> = self.sent.iter().filter(|t| now.saturating_duration_since(**t) < period).collect();
                if recent.len() < hits.max(1) {
                    return None;
                }
                let oldest = recent[recent.len() - hits.max(1)];
                Some((*oldest + period).saturating_duration_since(now))
            })
            .max()
            .unwrap_or(Duration::ZERO)
    }

    pub fn record(&mut self, at: Instant) {
        self.sent.retain(|t| at.saturating_duration_since(*t) < Duration::from_secs(3600));
        self.sent.push(at);
    }
}

const UA: &str = "poe-companion/0.3 (personal desktop tool)";

/// Talks to the official trade API, one request at a time, within its limits.
#[derive(Default)]
pub struct TradeClient {
    limiter: std::sync::Mutex<RateLimiter>,
    stats: std::sync::OnceLock<StatDb>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RareSearch {
    pub filters: Vec<Filter>,
    pub listings: Vec<Listing>,
    pub total: u64,
    /// The same search on the trade website.
    pub url: String,
}

impl TradeClient {
    fn call(&self, req: ureq::Request, body: Option<&Value>) -> Result<String, String> {
        // Wait our turn without holding the lock while sleeping.
        loop {
            let wait = self.limiter.lock().unwrap().wait(Instant::now());
            if wait.is_zero() {
                break;
            }
            std::thread::sleep(wait.min(Duration::from_secs(5)));
        }
        self.limiter.lock().unwrap().record(Instant::now());
        let req = req.set("User-Agent", UA).timeout(Duration::from_secs(20));
        let resp = match body {
            Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
            None => req.call(),
        };
        let resp = match resp {
            Ok(r) => r,
            Err(ureq::Error::Status(429, r)) => {
                let secs = r.header("Retry-After").unwrap_or("60").to_string();
                return Err(format!("Trang trade đang giới hạn tốc độ, thử lại sau {secs} giây."));
            }
            Err(e) => return Err(format!("Trang trade: {e}")),
        };
        if let Some(h) = resp.header("X-Rate-Limit-Ip") {
            self.limiter.lock().unwrap().set_rules(h);
        }
        resp.into_string().map_err(|e| e.to_string())
    }

    pub fn stats(&self) -> Result<&StatDb, String> {
        if let Some(s) = self.stats.get() {
            return Ok(s);
        }
        let db = StatDb::from_json(&self.call(ureq::get(&format!("{TRADE}/data/stats")), None)?)?;
        Ok(self.stats.get_or_init(|| db))
    }

    /// Searches the trade site and returns the 10 cheapest listings.
    pub fn search(&self, league: &str, item: &Item, filters: Vec<Filter>) -> Result<RareSearch, String> {
        let league_enc = league.replace(' ', "%20");
        let q = search_query(item, &filters);
        let r: Value = serde_json::from_str(&self.call(ureq::post(&format!("{TRADE}/search/{league_enc}")), Some(&q))?)
            .map_err(|e| e.to_string())?;
        let id = r["id"].as_str().ok_or("trade: no search id")?.to_string();
        let total = r["total"].as_u64().unwrap_or(0);
        let hashes: Vec<&str> = r["result"].as_array().map(|a| a.iter().filter_map(|h| h.as_str()).take(10).collect()).unwrap_or_default();
        let listings = if hashes.is_empty() {
            vec![]
        } else {
            parse_listings(&self.call(ureq::get(&format!("{TRADE}/fetch/{}?query={id}", hashes.join(","))), None)?)?
        };
        Ok(RareSearch { filters, listings, total, url: format!("https://www.pathofexile.com/trade/search/{league_enc}/{id}") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_item;

    const STATS: &str = r##"{"result":[
      {"id":"pseudo","label":"Pseudo","entries":[
        {"id":"pseudo.pseudo_total_life","text":"+# total maximum Life","type":"pseudo"},
        {"id":"pseudo.pseudo_total_elemental_resistance","text":"+#% total Elemental Resistance","type":"pseudo"}]},
      {"id":"explicit","label":"Explicit","entries":[
        {"id":"explicit.stat_3299347043","text":"+# to maximum Life","type":"explicit"},
        {"id":"explicit.stat_3372524247","text":"+#% to Fire Resistance","type":"explicit"},
        {"id":"explicit.stat_4220027924","text":"+#% to Cold Resistance","type":"explicit"},
        {"id":"explicit.stat_2250533757","text":"#% increased Movement Speed","type":"explicit"},
        {"id":"explicit.stat_1940865751","text":"Adds # to # Physical Damage (Local)","type":"explicit"},
        {"id":"explicit.stat_4080418644","text":"+# to Strength","type":"explicit"}]},
      {"id":"implicit","label":"Implicit","entries":[
        {"id":"implicit.stat_3299347043","text":"+# to maximum Life","type":"implicit"}]},
      {"id":"crafted","label":"Crafted","entries":[
        {"id":"crafted.stat_4220027924","text":"+#% to Cold Resistance","type":"crafted"}]}
    ]}"##;

    const BOOTS: &str = "Item Class: Boots\nRarity: Rare\nGale Track\nTwo-Toned Boots\n--------\nArmour: 120\n--------\nItem Level: 84\n--------\n+12 to maximum Life (implicit)\n--------\n+73 to maximum Life\n+40 to Strength\n+38% to Fire Resistance\n30% increased Movement Speed\n+20% to Cold Resistance (crafted)\n";

    #[test]
    fn template_replaces_numbers() {
        assert_eq!(template("+73 to maximum Life"), ("+# to maximum Life".to_string(), vec![73.0]));
        assert_eq!(template("Adds 10 to 22 Physical Damage"), ("Adds # to # Physical Damage".to_string(), vec![10.0, 22.0]));
        assert_eq!(template("+1.5% to Critical Strike Chance"), ("+#% to Critical Strike Chance".to_string(), vec![1.5]));
    }

    #[test]
    fn filters_from_item_lines_with_pseudo_totals() {
        let db = StatDb::from_json(STATS).unwrap();
        let f = item_filters(BOOTS, &db);
        let by = |id: &str| f.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id} missing in {f:#?}"));
        // Life: 12 implicit + 73 explicit + 40 str / 2 = 105.
        assert_eq!(by("pseudo.pseudo_total_life").value, Some(105.0));
        assert!(by("pseudo.pseudo_total_life").enabled);
        // Resistances: 38 fire + 20 crafted cold.
        assert_eq!(by("pseudo.pseudo_total_elemental_resistance").value, Some(58.0));
        let ms = by("explicit.stat_2250533757");
        assert_eq!((ms.value, ms.min, ms.enabled), (Some(30.0), Some(27.0), true));
        // Lines folded into a pseudo total are listed but off by default.
        assert!(!by("explicit.stat_3299347043").enabled);
        assert!(by("implicit.stat_3299347043").text.contains("(implicit)"));
        assert!(by("crafted.stat_4220027924").text.contains("Cold"));
        // Property lines are not stats.
        assert!(!f.iter().any(|x| x.text.starts_with("Item Level") || x.text.starts_with("Armour")));
    }

    #[test]
    fn local_stats_match_their_local_entry() {
        let db = StatDb::from_json(STATS).unwrap();
        let axe = "Item Class: One Hand Axes\nRarity: Rare\nX\nJade Hatchet\n--------\nItem Level: 80\n--------\nAdds 10 to 22 Physical Damage\n";
        let f = item_filters(axe, &db);
        assert_eq!(f[0].id, "explicit.stat_1940865751");
        assert_eq!(f[0].value, Some(16.0));
    }

    #[test]
    fn query_uses_base_and_enabled_filters_only() {
        let db = StatDb::from_json(STATS).unwrap();
        let item = parse_item(BOOTS).unwrap();
        let q = search_query(&item, &item_filters(BOOTS, &db));
        assert_eq!(q["query"]["type"], "Two-Toned Boots");
        assert_eq!(q["query"]["status"]["option"], "online");
        assert_eq!(q["sort"]["price"], "asc");
        let filters = q["query"]["stats"][0]["filters"].as_array().unwrap();
        assert!(filters.iter().any(|f| f["id"] == "explicit.stat_2250533757" && f["value"]["min"] == 27.0));
        assert!(!filters.iter().any(|f| f["id"] == "explicit.stat_3299347043"));
        assert_eq!(q["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"], "nonunique");
    }

    #[test]
    fn listings_parsed_from_fetch() {
        let j = r#"{"result":[{"id":"a","listing":{"indexed":"2026-12-14T10:00:00Z","account":{"name":"Seller#1"},"price":{"type":"~price","amount":15,"currency":"chaos"}},"item":{}},
                              {"id":"b","listing":{"indexed":"2026-12-14T09:00:00Z","account":{"name":"S2"},"price":null},"item":{}}]}"#;
        let l = parse_listings(j).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].amount, l[0].currency.as_str(), l[0].seller.as_str()), (15.0, "chaos", "Seller#1"));
    }

    #[test]
    fn rate_limiter_waits_when_a_rule_is_full() {
        let mut r = RateLimiter::default();
        r.set_rules("2:10:60,5:60:120");
        let t0 = Instant::now();
        assert_eq!(r.wait(t0), Duration::ZERO);
        r.record(t0);
        r.record(t0);
        // Third request within 10 s must wait until the first leaves the window.
        let w = r.wait(t0 + Duration::from_secs(3));
        assert!(w >= Duration::from_secs(7) && w <= Duration::from_secs(8), "{w:?}");
        assert_eq!(r.wait(t0 + Duration::from_secs(11)), Duration::ZERO);
    }
}
