use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GemInfo {
    pub name: String,
    /// Lowercase PoB tags, e.g. "cold", "spell", "support".
    pub tags: Vec<String>,
    pub support: bool,
}

pub struct GemDb {
    by_name: HashMap<String, GemInfo>,
}

impl GemDb {
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        let list: Vec<GemInfo> = serde_json::from_str(s)?;
        Ok(Self { by_name: list.into_iter().map(|g| (g.name.to_lowercase(), g)).collect() })
    }

    pub fn bundled() -> &'static GemDb {
        static DB: OnceLock<GemDb> = OnceLock::new();
        DB.get_or_init(|| GemDb::from_json(include_str!("../data/gems-3_30.json")).expect("bundled gems valid"))
    }

    /// Case-insensitive; also accepts the "X Support" spelling of support gems.
    pub fn get(&self, name: &str) -> Option<&GemInfo> {
        let key = name.trim().to_lowercase();
        self.by_name.get(&key).or_else(|| self.by_name.get(key.strip_suffix(" support")?))
    }

    /// Character level needed for the gem at gem level 1 (from PoB's skill
    /// data, `data/gem-levels.tsv`); None when unknown.
    pub fn level(&self, name: &str) -> Option<u32> {
        static LEVELS: OnceLock<HashMap<String, u32>> = OnceLock::new();
        let map = LEVELS.get_or_init(|| {
            include_str!("../data/gem-levels.tsv")
                .lines()
                .filter_map(|l| {
                    let (n, lv) = l.split_once('\t')?;
                    Some((n.to_lowercase(), lv.trim().parse().ok()?))
                })
                .collect()
        });
        let key = name.trim().to_lowercase();
        map.get(&key).or_else(|| map.get(key.strip_suffix(" support")?)).copied()
    }

    /// Socket colour the gem needs: 'R' strength, 'G' dexterity, 'B'
    /// intelligence, 'W' (any) when unknown.
    pub fn colour(&self, name: &str) -> char {
        let Some(g) = self.get(name) else { return 'W' };
        let has = |t: &str| g.tags.iter().any(|x| x == t);
        if has("strength") { 'R' } else if has("dexterity") { 'G' } else if has("intelligence") { 'B' } else { 'W' }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_colour_from_main_attribute() {
        let db = GemDb::bundled();
        assert_eq!(db.colour("Added Cold Damage"), 'G');
        assert_eq!(db.colour("Added Fire Damage Support"), 'R');
        assert_eq!(db.colour("Added Chaos Damage"), 'B');
        assert_eq!(db.colour("Made Up"), 'W');
    }

    #[test]
    fn bundled_has_cold_snap() {
        let g = GemDb::bundled().get("Cold Snap").unwrap();
        assert!(g.tags.contains(&"cold".to_string()));
        assert!(g.tags.contains(&"spell".to_string()));
        assert!(!g.support);
    }

    #[test]
    fn support_flag() {
        assert!(GemDb::bundled().get("Hypothermia").unwrap().support);
        assert!(GemDb::bundled().get("Elemental Focus").unwrap().support);
    }

    #[test]
    fn case_insensitive_and_support_suffix() {
        assert!(GemDb::bundled().get("cold snap").is_some());
        assert!(GemDb::bundled().get("Hypothermia Support").is_some());
        assert!(GemDb::bundled().get("Not A Gem").is_none());
    }
}
