use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Rarity { Normal, Magic, Rare, Unique, Relic }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mod { pub text: String, pub crafted: bool, pub fractured: bool }

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: u32,
    pub rarity: Rarity,
    pub name: String,
    pub base: String,
    pub level_req: Option<u32>,
    pub implicits: Vec<Mod>,
    pub explicits: Vec<Mod>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemSet { pub title: String, pub slots: Vec<(String, u32)> }

/// Parses PoB's item text (the game's copy-paste format plus PoB tags).
pub fn parse_item_text(id: u32, text: &str) -> Item {
    let mut item = Item { id, rarity: Rarity::Normal, name: String::new(), base: String::new(), level_req: None, implicits: vec![], explicits: vec![] };
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
    if let Some(r) = lines.peek().and_then(|l| l.strip_prefix("Rarity: ")) {
        item.rarity = match r.to_ascii_uppercase().as_str() {
            "MAGIC" => Rarity::Magic,
            "RARE" => Rarity::Rare,
            "UNIQUE" => Rarity::Unique,
            "RELIC" => Rarity::Relic,
            _ => Rarity::Normal,
        };
        lines.next();
    }
    item.name = lines.next().unwrap_or_default().to_string();
    item.base = if matches!(item.rarity, Rarity::Rare | Rarity::Unique | Rarity::Relic) {
        lines.next().unwrap_or_default().to_string()
    } else {
        item.name.clone()
    };
    let rest: Vec<&str> = lines.collect();
    let implicits_at = rest.iter().position(|l| l.starts_with("Implicits:"));
    let body_start = match implicits_at {
        Some(i) => {
            let n: usize = rest[i]["Implicits:".len()..].trim().parse().unwrap_or(0);
            for l in rest.iter().skip(i + 1).take(n) {
                item.implicits.push(parse_mod(l));
            }
            i + 1 + n
        }
        None => 0,
    };
    for (i, l) in rest.iter().enumerate() {
        if let Some(v) = l.strip_prefix("LevelReq:") {
            item.level_req = v.trim().parse().ok();
        }
        if i < body_start || is_metadata(l) {
            continue;
        }
        item.explicits.push(parse_mod(l));
    }
    item
}

const METADATA: [&str; 30] = [
    "Unique ID:", "Item Level:", "Quality:", "Sockets:", "LevelReq:", "Variant:", "Selected Variant:", "Radius:",
    "Limited to:", "Has Alt Variant", "Has Variants", "Crafted:", "Prefix:", "Suffix:", "Catalyst:", "CatalystQuality:",
    "Talisman Tier:", "Armour:", "Evasion:", "Energy Shield:", "Ward:", "Requires", "League:", "Source:", "Upgrade:",
    "Cluster Jewel Skill:", "Cluster Jewel Node Count:", "ArmourBasePercentile:", "EvasionBasePercentile:", "EnergyShieldBasePercentile:",
];
const STATUS: [&str; 10] = [
    "Corrupted", "Mirrored", "Split", "Shaper Item", "Elder Item", "Crusader Item", "Hunter Item", "Redeemer Item", "Warlord Item", "Synthesised Item",
];

fn is_metadata(line: &str) -> bool {
    METADATA.iter().any(|m| line.starts_with(m)) || STATUS.contains(&line)
}

/// Strips PoB's leading `{tag}` markers, remembering crafted/fractured.
fn parse_mod(line: &str) -> Mod {
    let mut rest = line;
    let (mut crafted, mut fractured) = (false, false);
    while let Some(stripped) = rest.strip_prefix('{') {
        let Some(end) = stripped.find('}') else { break };
        match &stripped[..end] {
            "crafted" => crafted = true,
            "fractured" => fractured = true,
            _ => {}
        }
        rest = &stripped[end + 1..];
    }
    Mod { text: rest.trim().to_string(), crafted, fractured }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RARE: &str = "Rarity: RARE\nDoom Shell\nAstral Plate\nUnique ID: abc\nItem Level: 84\nLevelReq: 62\nImplicits: 1\n+10% to all Elemental Resistances\n+95 to maximum Life\n{crafted}+30% to Cold Resistance\n{fractured}{range:0.5}+40 to Strength\n";

    fn texts(m: &[Mod]) -> Vec<&str> {
        m.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn parse_rare() {
        let i = parse_item_text(7, RARE);
        assert_eq!(i.id, 7);
        assert_eq!(i.rarity, Rarity::Rare);
        assert_eq!((i.name.as_str(), i.base.as_str()), ("Doom Shell", "Astral Plate"));
        assert_eq!(i.level_req, Some(62));
        assert_eq!(texts(&i.implicits), vec!["+10% to all Elemental Resistances"]);
        assert_eq!(texts(&i.explicits), vec!["+95 to maximum Life", "+30% to Cold Resistance", "+40 to Strength"]);
        assert!(i.explicits[1].crafted && !i.explicits[1].fractured);
        assert!(i.explicits[2].fractured && !i.explicits[2].crafted);
    }

    #[test]
    fn parse_unique_no_implicits() {
        let i = parse_item_text(1, "Rarity: UNIQUE\nTabula Rasa\nSimple Robe\nVariant: Current\nSelected Variant: 1\nImplicits: 0\nItem has no Level requirement\n");
        assert_eq!(i.rarity, Rarity::Unique);
        assert_eq!(i.base, "Simple Robe");
        assert!(i.implicits.is_empty());
        assert_eq!(texts(&i.explicits), vec!["Item has no Level requirement"]);
    }

    #[test]
    fn parse_magic_single_name_line() {
        let i = parse_item_text(1, "Rarity: MAGIC\nSapphire Flask of Heat\nImplicits: 0\n+1 to Maximum Charges\n");
        assert_eq!(i.rarity, Rarity::Magic);
        assert_eq!(i.name, "Sapphire Flask of Heat");
        assert_eq!(i.base, "Sapphire Flask of Heat");
        assert_eq!(texts(&i.explicits), vec!["+1 to Maximum Charges"]);
    }

    #[test]
    fn skips_metadata_and_status_lines() {
        let i = parse_item_text(1, "Rarity: RARE\nA\nB\nQuality: 20\nSockets: R-R\nRadius: Large\nLimited to: 1\nHas Alt Variant: true\nImplicits: 0\n+1 to Life\nCorrupted\nMirrored\n");
        assert_eq!(texts(&i.explicits), vec!["+1 to Life"]);
    }

    #[test]
    fn no_implicits_line_everything_after_name_is_explicit() {
        let i = parse_item_text(1, "Rarity: RARE\nA\nB\nItem Level: 80\n+50 to Life\n");
        assert_eq!(texts(&i.explicits), vec!["+50 to Life"]);
    }

    #[test]
    fn tolerates_garbage() {
        let i = parse_item_text(1, "");
        assert!(i.explicits.is_empty());
        let i = parse_item_text(1, "Rarity: RARE\n");
        assert_eq!(i.name, "");
    }
}
