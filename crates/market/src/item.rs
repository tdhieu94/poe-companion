//! Parses the text the game copies for an item (Ctrl+C over it).
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub class: String,
    pub rarity: String,
    /// Unique/rare name, or the item's name for currency, gems and cards.
    pub name: String,
    /// Base type for uniques, rares and normal items; empty otherwise.
    pub base: String,
    pub links: u8,
    pub gem_level: Option<u8>,
    pub quality: u8,
    pub corrupted: bool,
    pub map_tier: Option<u8>,
    pub stack: Option<u32>,
    pub item_level: Option<u8>,
}

/// None when the text is not an item copied from the game.
pub fn parse_item(text: &str) -> Option<Item> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let header: Vec<&str> = lines.iter().copied().take_while(|l| !l.starts_with("--------")).filter(|l| !l.is_empty()).collect();
    let class = header.iter().find_map(|l| l.strip_prefix("Item Class: "))?.trim().to_string();
    let rarity = header.iter().find_map(|l| l.strip_prefix("Rarity: "))?.trim().to_string();
    let names: Vec<&str> = header.iter().copied().filter(|l| !l.starts_with("Item Class: ") && !l.starts_with("Rarity: ")).collect();
    let name = names.first()?.to_string();
    let base = match (names.get(1), rarity.as_str()) {
        (Some(b), _) => b.to_string(),
        (None, "Normal") => name.clone(),
        _ => String::new(),
    };

    let value = |key: &str| lines.iter().find_map(|l| l.strip_prefix(key)).map(str::trim);
    let number = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok();
    let first_number = |s: &str| number(s.split(|c: char| c == ' ' || c == '/').next().unwrap_or(""));
    let links = value("Sockets: ")
        .map(|s| s.split_whitespace().map(|g| g.split('-').count()).max().unwrap_or(0) as u8)
        .unwrap_or(0);

    Some(Item {
        class,
        rarity,
        name,
        base,
        links,
        gem_level: value("Level: ").filter(|_| lines.iter().any(|l| l.starts_with("Rarity: Gem"))).and_then(first_number).map(|n| n as u8),
        quality: value("Quality: ").and_then(first_number).unwrap_or(0) as u8,
        corrupted: lines.iter().any(|l| *l == "Corrupted"),
        map_tier: value("Map Tier: ").and_then(first_number).map(|n| n as u8),
        stack: value("Stack Size: ").and_then(first_number),
        item_level: value("Item Level: ").and_then(first_number).map(|n| n as u8),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABULA: &str = "Item Class: Body Armours\r\nRarity: Unique\r\nTabula Rasa\r\nSimple Robe\r\n--------\r\nSockets: W-W-W-W-W-W \r\n--------\r\nItem Level: 68\r\n--------\r\nItem has no Level requirement\r\n--------\r\nCorrupted\r\n";
    const GEM: &str = "Item Class: Skill Gems\nRarity: Gem\nArc of Surging\n--------\nSpell, Chaining, Lightning\nLevel: 20 (Max)\nQuality: +20% (augmented)\n--------\nRequirements:\nLevel: 70\n";
    const CHAOS: &str = "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 7/20\n--------\nReforges a rare item with new random modifiers\n";
    const RARE: &str = "Item Class: Boots\nRarity: Rare\nGale Track\nTwo-Toned Boots\n--------\nQuality: +12% (augmented)\nSockets: R-G B \n--------\nItem Level: 84\n";
    const MAGIC: &str = "Item Class: Gloves\nRarity: Magic\nHale Fishscale Gauntlets of Haste\n--------\nItem Level: 30\n";
    const MAP: &str = "Item Class: Maps\nRarity: Normal\nCemetery Map\n--------\nMap Tier: 16\n--------\nItem Level: 83\n";

    #[test]
    fn unique_with_links_and_corruption() {
        let i = parse_item(TABULA).unwrap();
        assert_eq!((i.class.as_str(), i.rarity.as_str(), i.name.as_str(), i.base.as_str()), ("Body Armours", "Unique", "Tabula Rasa", "Simple Robe"));
        assert_eq!(i.links, 6);
        assert!(i.corrupted);
        assert_eq!(i.item_level, Some(68));
    }

    #[test]
    fn gem_level_and_quality() {
        let i = parse_item(GEM).unwrap();
        assert_eq!(i.name, "Arc of Surging");
        assert_eq!((i.gem_level, i.quality), (Some(20), 20));
        assert!(!i.corrupted);
    }

    #[test]
    fn currency_stack() {
        let i = parse_item(CHAOS).unwrap();
        assert_eq!((i.rarity.as_str(), i.name.as_str(), i.stack), ("Currency", "Chaos Orb", Some(7)));
    }

    #[test]
    fn rare_links_count_largest_group_only() {
        let i = parse_item(RARE).unwrap();
        assert_eq!((i.name.as_str(), i.base.as_str(), i.links, i.quality), ("Gale Track", "Two-Toned Boots", 2, 12));
    }

    #[test]
    fn magic_and_map() {
        let m = parse_item(MAGIC).unwrap();
        assert_eq!((m.name.as_str(), m.base.as_str()), ("Hale Fishscale Gauntlets of Haste", ""));
        let map = parse_item(MAP).unwrap();
        assert_eq!((map.name.as_str(), map.base.as_str(), map.map_tier), ("Cemetery Map", "Cemetery Map", Some(16)));
    }

    #[test]
    fn other_text_is_not_an_item() {
        assert!(parse_item("hello world").is_none());
        assert!(parse_item("").is_none());
    }
}
