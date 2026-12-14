//! Splits item mods into "core" (what the build scales with) and "support".
//! A heuristic: the UI labels it as an automatic suggestion.
use crate::GemInfo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Defense { Life, EnergyShield, Hybrid, Ward }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ModRole { Core, Support }

#[derive(Debug, Clone, Serialize)]
pub struct BuildProfile {
    /// Lowercase phrases that mark a mod as core.
    pub keywords: Vec<String>,
    pub defense: Defense,
}

impl BuildProfile {
    /// `gems`: the main active gem and the supports linked to it.
    pub fn from_main_skill(gems: &[&GemInfo], defense: Defense) -> Self {
        let mut keywords: Vec<String> = Vec::new();
        for g in gems {
            for t in &g.tags {
                for k in tag_keywords(t) {
                    if !keywords.iter().any(|x| x == k) {
                        keywords.push(k.to_string());
                    }
                }
            }
        }
        Self { keywords, defense }
    }
}

fn tag_keywords(tag: &str) -> &'static [&'static str] {
    match tag {
        "cold" => &["cold"],
        "fire" => &["fire"],
        "lightning" => &["lightning"],
        "chaos" => &["chaos"],
        "physical" => &["physical"],
        "spell" => &["spell"],
        "attack" => &["attack"],
        "projectile" => &["projectile"],
        "minion" => &["minion"],
        "totem" => &["totem"],
        "trap" => &["trap"],
        "mine" => &["mine"],
        "area" => &["area of effect"],
        "duration" => &["duration"],
        "bow" => &["bow"],
        "melee" => &["melee"],
        "critical" => &["critical"],
        "brand" => &["brand"],
        "damage_over_time" => &["damage over time"],
        _ => &[],
    }
}

fn defense_keywords(d: Defense) -> &'static [&'static str] {
    match d {
        Defense::Life => &["maximum life"],
        Defense::EnergyShield => &["energy shield"],
        Defense::Hybrid => &["maximum life", "energy shield"],
        Defense::Ward => &["ward"],
    }
}

const ATTRIBUTES: [&str; 4] = ["to strength", "to dexterity", "to intelligence", "to all attributes"];

pub fn classify(text: &str, p: &BuildProfile) -> ModRole {
    let t = text.to_lowercase();
    if t.contains("resistance") || ATTRIBUTES.iter().any(|a| t.contains(a)) {
        return ModRole::Support;
    }
    let hit = p.keywords.iter().any(|k| t.contains(k.as_str())) || defense_keywords(p.defense).iter().any(|k| t.contains(k));
    if hit { ModRole::Core } else { ModRole::Support }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gem(tags: &[&str]) -> GemInfo {
        GemInfo { name: "x".into(), tags: tags.iter().map(|t| t.to_string()).collect(), support: false }
    }

    fn cold_dot(defense: Defense) -> BuildProfile {
        let a = gem(&["cold", "spell", "area", "damage_over_time"]);
        let b = gem(&["cold", "support"]);
        BuildProfile::from_main_skill(&[&a, &b], defense)
    }

    #[test]
    fn cold_dot_mult_is_core() {
        assert_eq!(classify("+25% to Cold Damage over Time Multiplier", &cold_dot(Defense::Life)), ModRole::Core);
        assert_eq!(classify("30% increased Spell Damage", &cold_dot(Defense::Life)), ModRole::Core);
    }

    #[test]
    fn life_is_core_for_life_build() {
        assert_eq!(classify("+95 to maximum Life", &cold_dot(Defense::Life)), ModRole::Core);
    }

    #[test]
    fn es_is_support_for_life_build_and_core_for_es() {
        assert_eq!(classify("+60 to maximum Energy Shield", &cold_dot(Defense::Life)), ModRole::Support);
        assert_eq!(classify("+60 to maximum Energy Shield", &cold_dot(Defense::EnergyShield)), ModRole::Core);
        assert_eq!(classify("+60 to maximum Energy Shield", &cold_dot(Defense::Hybrid)), ModRole::Core);
    }

    #[test]
    fn cold_res_is_support() {
        assert_eq!(classify("+30% to Cold Resistance", &cold_dot(Defense::Life)), ModRole::Support);
        assert_eq!(classify("+10% to all Elemental Resistances", &cold_dot(Defense::Life)), ModRole::Support);
    }

    #[test]
    fn strength_is_support() {
        assert_eq!(classify("+40 to Strength", &cold_dot(Defense::Life)), ModRole::Support);
        assert_eq!(classify("+12 to all Attributes", &cold_dot(Defense::Life)), ModRole::Support);
    }

    #[test]
    fn gem_level_matching_is_core() {
        assert_eq!(classify("+1 to Level of all Cold Spell Skill Gems", &cold_dot(Defense::Life)), ModRole::Core);
        assert_eq!(classify("+1 to Level of all Fire Spell Skill Gems", &cold_dot(Defense::Life)), ModRole::Core);
    }

    #[test]
    fn unrelated_is_support() {
        assert_eq!(classify("10% increased Movement Speed", &cold_dot(Defense::Life)), ModRole::Support);
        assert_eq!(classify("Adds 5 to 10 Fire Damage to Attacks", &cold_dot(Defense::Life)), ModRole::Support);
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(classify("+95 TO MAXIMUM LIFE", &cold_dot(Defense::Life)), ModRole::Core);
    }

    #[test]
    fn ward_and_minions() {
        let m = gem(&["minion", "physical"]);
        let p = BuildProfile::from_main_skill(&[&m], Defense::Ward);
        assert_eq!(classify("Minions deal 20% increased Damage", &p), ModRole::Core);
        assert_eq!(classify("+100 to Ward", &p), ModRole::Core);
    }
}
