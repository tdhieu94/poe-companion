//! Makes the suggested gear and gems stand out in game, without touching the
//! game: loot filter rules (a `.filter` file the game reads) and search
//! strings to paste into the stash or vendor search box.
use crate::GuideStage;
use pob::Rarity;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub const START: &str = "# --- poe-companion start ---";
pub const END: &str = "# --- poe-companion end ---";
/// The game's stash and vendor search box takes at most this many characters.
pub const SEARCH_MAX: usize = 50;

/// Item base types the game knows (from PoB data; see tools/filter-names).
fn item_bases() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| include_str!("../data/item-bases.txt").lines().map(str::trim).filter(|l| !l.is_empty()).collect())
}

/// PoB gem name → the gem's base type in game.
fn gem_bases() -> &'static HashMap<String, &'static str> {
    static M: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    M.get_or_init(|| {
        include_str!("../data/gem-bases.tsv")
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(name, base)| (name.trim().to_lowercase(), base.trim()))
            .collect()
    })
}

/// The base type of a suggested item: the base itself, or for a magic item
/// (whose PoB name holds prefix + base + suffix) the longest base inside it.
/// None when the game would not know the name.
pub fn item_base(base: &str) -> Option<&'static str> {
    let base = base.trim();
    if let Some(b) = item_bases().get(base) {
        return Some(b);
    }
    item_bases()
        .iter()
        .filter(|b| base.split(' ').count() > 1 && contains_words(base, b))
        .max_by_key(|b| b.len())
        .copied()
}

fn contains_words(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        let before = hay[..i].chars().last();
        let after = hay[i + needle.len()..].chars().next();
        before.is_none_or(|c| c == ' ') && after.is_none_or(|c| c == ' ')
    })
}

/// The base type of a gem in game: transfigured gems drop as their original
/// gem, support gems end in " Support". None for unknown gems.
pub fn gem_base(name: &str) -> Option<&'static str> {
    let key = name.trim().to_lowercase();
    let m = gem_bases();
    m.get(&key).or_else(|| m.get(key.strip_suffix(" support")?)).copied()
}

/// Loot filter blocks for the stage's gear, jewels and gems, between the
/// START/END markers. Only `Show` blocks, so nothing is ever hidden.
pub fn filter_rules(stage: &GuideStage, build_name: &str) -> String {
    let items = stage.gear.iter().map(|g| &g.item).chain(stage.jewels.iter());
    let (mut uniques, mut bases) = (Vec::new(), Vec::new());
    for it in items {
        let list = if it.rarity == Rarity::Unique { &mut uniques } else { &mut bases };
        if let Some(b) = item_base(&it.base).or_else(|| item_base(&it.name)) {
            push_unique(list, b);
        }
    }
    let mut gems = Vec::new();
    for g in stage.gems.iter().filter(|g| g.enabled).flat_map(|g| g.gems.iter()).filter(|g| g.enabled) {
        if let Some(b) = gem_base(&g.name) {
            push_unique(&mut gems, b);
        }
    }

    let mut out = format!("{START}\n# Suggested by poe-companion: {build_name}, stage {}\n\n", stage.stage.title);
    if !uniques.is_empty() {
        out += &block("Rarity Unique", &uniques, "SetFontSize 45\n    SetTextColor 175 96 37\n    SetBorderColor 255 200 0\n    SetBackgroundColor 40 20 0 240\n    PlayAlertSound 3 300\n    PlayEffect Orange\n    MinimapIcon 0 Orange Star");
    }
    if !bases.is_empty() {
        out += &block("Rarity <= Rare", &bases, "SetFontSize 42\n    SetBorderColor 0 240 190\n    SetBackgroundColor 0 60 50 230\n    PlayAlertSound 2 250\n    PlayEffect Cyan\n    MinimapIcon 1 Cyan Diamond");
    }
    if !gems.is_empty() {
        out += &block("Class == \"Skill Gems\" \"Support Gems\"", &gems, "SetFontSize 40\n    SetBorderColor 30 200 200\n    SetBackgroundColor 0 40 60 230\n    PlayEffect Cyan Temp\n    MinimapIcon 2 Cyan Triangle");
    }
    out + END + "\n"
}

fn push_unique(list: &mut Vec<String>, name: &str) {
    if !name.is_empty() && !list.iter().any(|x| x == name) {
        list.push(name.to_string());
    }
}

fn block(condition: &str, names: &[String], style: &str) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{}\"", n.replace('"', ""))).collect();
    format!("Show\n    {condition}\n    BaseType == {}\n    {style}\n\n", quoted.join(" "))
}

/// Our rules on top of the player's own filter (first matching block wins),
/// dropping any older poe-companion section the base already holds.
pub fn merge_filter(ours: &str, base: Option<&str>) -> String {
    let Some(base) = base else { return ours.to_string() };
    let base = base.trim_start_matches('\u{feff}');
    let rest = match (base.find(START), base.find(END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &base[..a], &base[b + END.len()..]),
        _ => base.to_string(),
    };
    format!("{ours}\n{}", rest.trim_start())
}

/// Quoted regex strings for the search box, each at most SEARCH_MAX chars,
/// that together match every suggested base type.
pub fn search_strings(stage: &GuideStage) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for it in stage.gear.iter().map(|g| &g.item).chain(stage.jewels.iter()) {
        let Some(base) = item_base(&it.base).or_else(|| item_base(&it.name)) else { continue };
        let p: String = base.to_lowercase().chars().take(10).collect();
        push_unique(&mut parts, p.trim_end());
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for p in parts {
        // Two quote marks plus a "|" separator when not first.
        if !cur.is_empty() && cur.len() + 1 + p.len() + 2 > SEARCH_MAX {
            out.push(format!("\"{cur}\""));
            cur.clear();
        }
        if !cur.is_empty() {
            cur.push('|');
        }
        cur += &p;
    }
    if !cur.is_empty() {
        out.push(format!("\"{cur}\""));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GearSlot, GuideItem, Stage};
    use pob::{Gem, SkillGroup};

    fn item(rarity: Rarity, name: &str, base: &str) -> GuideItem {
        GuideItem { rarity, name: name.into(), base: base.into(), core: vec![], support: vec![], implicits: vec![] }
    }

    fn stage() -> GuideStage {
        let gem = |n: &str, on: bool| Gem { name: n.into(), level: 1, quality: 0, enabled: on };
        GuideStage {
            stage: Stage { title: "Lv 12".into(), from_level: 12, to_level: 30, spec_index: None, item_set_index: None, skill_set_index: None },
            gems: vec![SkillGroup {
                slot: None,
                label: None,
                enabled: true,
                gems: vec![gem("Arc", true), gem("Elemental Focus", true), gem("Faster Casting", false)],
                main_active: 0,
            }],
            main_skill: Some("Arc".into()),
            gear: vec![
                GearSlot { slot: "Body Armour".into(), item: item(Rarity::Unique, "Tabula Rasa", "Simple Robe") },
                GearSlot { slot: "Boots".into(), item: item(Rarity::Rare, "Doom Stride", "Two-Toned Boots") },
                GearSlot { slot: "Helmet".into(), item: item(Rarity::Rare, "Mind Cap", "Hubris Circlet") },
            ],
            jewels: vec![item(Rarity::Rare, "Gloom", "Cobalt Jewel")],
            notes: vec![],
        }
    }

    #[test]
    fn filter_shows_suggested_bases_uniques_and_enabled_gems() {
        let f = filter_rules(&stage(), "Arc Witch");
        assert!(f.starts_with(START) && f.trim_end().ends_with(END), "{f}");
        assert!(f.contains("Arc Witch"));
        assert!(!f.contains("Hide"));
        // Unique: its base, unique rarity only.
        assert!(f.contains("Rarity Unique\n    BaseType == \"Simple Robe\""), "{f}");
        // Rare suggestions: any non-unique copy of the base, to pick up or craft on.
        assert!(f.contains("Rarity <= Rare\n    BaseType == \"Two-Toned Boots\" \"Hubris Circlet\" \"Cobalt Jewel\""), "{f}");
        // Gems: support gems carry the " Support" suffix in game; disabled ones are left out.
        assert!(f.contains("Class == \"Skill Gems\" \"Support Gems\"\n    BaseType == \"Arc\" \"Elemental Focus Support\""), "{f}");
        assert!(!f.contains("Faster Casting"));
        assert!(f.contains("PlayEffect"));
    }

    #[test]
    fn filter_names_only_base_types_the_game_knows() {
        let mut st = stage();
        // Transfigured gems drop as their original gem; unknown names would break the whole filter.
        st.gems[0].gems.push(Gem { name: "Lancing Steel of Spraying".into(), level: 1, quality: 0, enabled: true });
        st.gems[0].gems.push(Gem { name: "Made Up Gem".into(), level: 1, quality: 0, enabled: true });
        // A magic item's "base" from PoB is its full name.
        st.gear.push(GearSlot { slot: "Gloves".into(), item: item(Rarity::Magic, "x", "Hale Fishscale Gauntlets of Haste") });
        st.gear.push(GearSlot { slot: "Ring".into(), item: item(Rarity::Rare, "x", "Nonexistent Thing") });
        let f = filter_rules(&st, "b");
        assert!(f.contains("\"Arc\" \"Elemental Focus Support\" \"Lancing Steel\"\n"), "{f}");
        assert!(!f.contains("Spraying") && !f.contains("Made Up") && !f.contains("Nonexistent"), "{f}");
        assert!(f.contains("\"Fishscale Gauntlets\""), "{f}");
        assert!(!f.contains("Hale"), "{f}");
        let s = search_strings(&st).join(" ");
        assert!(s.contains("fishscale") && !s.contains("nonexist"), "{s}");
    }

    #[test]
    fn merge_puts_ours_first_and_replaces_old_section() {
        let ours = filter_rules(&stage(), "Arc Witch");
        let base = format!("{START}\nShow\n    BaseType == \"Old\"\n{END}\nShow\n    Class == \"Currency\"\n");
        let merged = merge_filter(&ours, Some(&base));
        assert!(merged.starts_with(START));
        assert!(!merged.contains("\"Old\""), "{merged}");
        assert!(merged.contains("Class == \"Currency\""));
        assert_eq!(merged.matches(START).count(), 1);
        assert_eq!(merge_filter(&ours, None), ours);
        // A byte-order mark from the base file must not land mid-file.
        assert!(!merge_filter(&ours, Some("\u{feff}Show\n")).contains('\u{feff}'));
    }

    #[test]
    fn search_strings_fit_box_and_cover_every_base() {
        let s = search_strings(&stage());
        assert!(!s.is_empty());
        for x in &s {
            assert!(x.len() <= SEARCH_MAX && x.starts_with('"') && x.ends_with('"'), "{x}");
        }
        let all = s.join(" ").to_lowercase();
        for base in ["simple robe", "two-toned boots", "hubris circlet", "cobalt jewel"] {
            let prefix: String = base.chars().take(10).collect();
            assert!(all.contains(prefix.trim_end()), "{base} missing in {all}");
        }
    }
}
