//! Decodes Path of Building (POE1) export codes.
mod items;
mod skills;

pub use items::{parse_item_text, Item, ItemSet, Mod, Rarity};
pub use skills::{Gem, SkillGroup, SkillSet};
use base64::Engine;
use serde::Serialize;
use std::io::{Read, Write};

#[derive(Debug, Clone, Default, Serialize)]
pub struct PobBuild {
    pub class_name: String,
    pub ascendancy: Option<String>,
    pub level: u32,
    pub specs: Vec<TreeSpec>,
    pub items: Vec<Item>,
    pub item_sets: Vec<ItemSet>,
    pub skill_sets: Vec<SkillSet>,
    /// (tree node id, item id) of jewels socketed in the active spec.
    pub jewel_sockets: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TreeSpec {
    pub title: String,
    pub tree_version: String,
    pub nodes: Vec<u32>,
    /// (mastery node id, chosen effect id)
    pub mastery_effects: Vec<(u32, u32)>,
}

#[derive(Debug, thiserror::Error)]
pub enum PobError {
    #[error("Đây là đường link, hãy mở link và bấm Export để lấy mã")]
    IsLink,
    #[error("Mã PoB không hợp lệ")]
    InvalidCode,
    #[error("Không đọc được build: {0}")]
    Xml(String),
}

/// Removes PoB colour codes (`^1`, `^xRRGGBB`) and `{1,2}` link tags from a set title.
fn clean_title(t: &str) -> String {
    let mut out = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '^' if chars.peek().is_some_and(|d| d.is_ascii_digit()) => {
                chars.next();
            }
            '^' if chars.peek() == Some(&'x') => {
                chars.next();
                for _ in 0..6 {
                    chars.next_if(|d| d.is_ascii_hexdigit());
                }
            }
            '{' if t.contains('}') => {
                for d in chars.by_ref() {
                    if d == '}' {
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn decode_build_code(code: &str) -> Result<PobBuild, PobError> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    // '.' and ':' never appear in base64, so any of them means a pasted link.
    if code.contains('.') || code.contains("://") {
        return Err(PobError::IsLink);
    }
    let std_b64: String = code
        .trim_end_matches('=')
        .chars()
        .map(|c| match c { '-' => '+', '_' => '/', c => c })
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD_NO_PAD
        .decode(std_b64)
        .map_err(|_| PobError::InvalidCode)?;
    if bytes.is_empty() {
        return Err(PobError::InvalidCode);
    }
    let xml = inflate(&bytes).ok_or(PobError::InvalidCode)?;
    parse_xml(&xml)
}

fn inflate(bytes: &[u8]) -> Option<String> {
    let mut out = String::new();
    if flate2::read::ZlibDecoder::new(bytes).read_to_string(&mut out).is_ok() {
        return Some(out);
    }
    out.clear();
    flate2::read::DeflateDecoder::new(bytes).read_to_string(&mut out).ok()?;
    Some(out)
}

fn parse_xml(xml: &str) -> Result<PobBuild, PobError> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| PobError::Xml(e.to_string()))?;
    let build = doc
        .descendants()
        .find(|n| n.has_tag_name("Build"))
        .ok_or_else(|| PobError::Xml("thiếu thẻ Build".into()))?;
    let class_name = build.attribute("className").unwrap_or_default().to_string();
    let ascendancy = build
        .attribute("ascendClassName")
        .filter(|a| !a.is_empty() && *a != "None")
        .map(str::to_string);
    let level = build.attribute("level").and_then(|l| l.parse().ok()).unwrap_or(1);
    let specs = doc
        .descendants()
        .filter(|n| n.has_tag_name("Spec"))
        .map(|s| TreeSpec {
            title: clean_title(s.attribute("title").unwrap_or_default()),
            tree_version: s.attribute("treeVersion").unwrap_or_default().to_string(),
            nodes: parse_ids(s.attribute("nodes").unwrap_or_default()),
            mastery_effects: parse_masteries(s.attribute("masteryEffects").unwrap_or_default()),
        })
        .collect();
    let active_spec: usize = doc
        .descendants()
        .find(|n| n.has_tag_name("Tree"))
        .and_then(|t| t.attribute("activeSpec"))
        .and_then(|a| a.parse().ok())
        .unwrap_or(1);
    let jewel_sockets = doc
        .descendants()
        .filter(|n| n.has_tag_name("Spec"))
        .nth(active_spec.saturating_sub(1))
        .map(|spec| {
            spec.descendants()
                .filter(|n| n.has_tag_name("Socket"))
                .filter_map(|s| Some((s.attribute("nodeId")?.parse().ok()?, s.attribute("itemId")?.parse().ok()?)))
                .filter(|&(_, item): &(u32, u32)| item != 0)
                .collect()
        })
        .unwrap_or_default();
    let items = doc
        .descendants()
        .filter(|n| n.has_tag_name("Item"))
        .filter_map(|n| {
            let id = n.attribute("id")?.parse().ok()?;
            let text: String = n.children().filter_map(|c| c.text()).collect();
            Some(parse_item_text(id, &text))
        })
        .collect();
    let item_sets = doc
        .descendants()
        .filter(|n| n.has_tag_name("ItemSet"))
        .map(|set| ItemSet {
            title: clean_title(set.attribute("title").unwrap_or("Default")),
            slots: set
                .children()
                .filter(|c| c.has_tag_name("Slot"))
                .filter_map(|c| Some((c.attribute("name")?.to_string(), c.attribute("itemId")?.parse().ok()?)))
                .filter(|(_, id): &(String, u32)| *id != 0)
                .collect(),
        })
        .collect();
    let skill_sets = parse_skill_sets(&doc);
    Ok(PobBuild { class_name, ascendancy, level, specs, items, item_sets, skill_sets, jewel_sockets })
}

fn parse_skill_sets(doc: &roxmltree::Document) -> Vec<SkillSet> {
    let group = |s: roxmltree::Node| SkillGroup {
        slot: s.attribute("slot").filter(|v| !v.is_empty()).map(str::to_string),
        label: s.attribute("label").filter(|v| !v.is_empty()).map(str::to_string),
        enabled: s.attribute("enabled") != Some("false"),
        main_active: s.attribute("mainActiveSkill").and_then(|v| v.parse().ok()).unwrap_or(1),
        gems: s
            .children()
            .filter(|g| g.has_tag_name("Gem"))
            .map(|g| Gem {
                name: g.attribute("nameSpec").unwrap_or_default().to_string(),
                level: g.attribute("level").and_then(|v| v.parse().ok()).unwrap_or(1),
                quality: g.attribute("quality").and_then(|v| v.parse().ok()).unwrap_or(0),
                enabled: g.attribute("enabled") != Some("false"),
            })
            .collect(),
    };
    let Some(skills) = doc.descendants().find(|n| n.has_tag_name("Skills")) else { return vec![] };
    let sets: Vec<SkillSet> = skills
        .children()
        .filter(|n| n.has_tag_name("SkillSet"))
        .map(|set| SkillSet {
            title: clean_title(set.attribute("title").unwrap_or("Default")),
            groups: set.children().filter(|c| c.has_tag_name("Skill")).map(group).collect(),
        })
        .collect();
    if !sets.is_empty() {
        return sets;
    }
    // Older PoB files: <Skill> directly under <Skills>.
    vec![SkillSet { title: "Default".into(), groups: skills.children().filter(|c| c.has_tag_name("Skill")).map(group).collect() }]
}

fn parse_ids(s: &str) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for id in s.split(',').filter_map(|x| x.trim().parse().ok()) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `"{10118,19002},{123,456}"` → `[(10118, 19002), (123, 456)]`
fn parse_masteries(s: &str) -> Vec<(u32, u32)> {
    s.split('}')
        .filter_map(|pair| {
            let mut it = pair.trim_start_matches([',', '{']).split(',');
            Some((it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?))
        })
        .collect()
}

/// zlib + URL-safe base64, the way PoB exports. Used by tests.
pub fn encode_xml_for_test(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE.encode(z.finish().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../tests/fixtures/sample.xml");

    #[test]
    fn roundtrip() {
        let b = decode_build_code(&encode_xml_for_test(SAMPLE)).unwrap();
        assert_eq!(b.class_name, "Shadow");
        assert_eq!(b.ascendancy.as_deref(), Some("Trickster"));
        assert_eq!(b.level, 68);
        assert_eq!(b.specs.len(), 2);
        assert_eq!(b.specs[0].title, "Lv 30");
        assert_eq!(b.specs[1].tree_version, "3_30");
        assert_eq!(b.specs[1].nodes, vec![44683, 45272, 58229, 10118]);
        assert_eq!(b.specs[1].mastery_effects, vec![(10118, 19002)]);
        assert!(b.specs[0].mastery_effects.is_empty());
    }

    #[test]
    fn whitespace_and_newlines_stripped() {
        let code = encode_xml_for_test(SAMPLE);
        let (a, b) = code.split_at(20);
        let messy = format!("  {a}\r\n {b}\n\t");
        assert_eq!(decode_build_code(&messy).unwrap().specs.len(), 2);
    }

    #[test]
    fn standard_base64_also_accepted() {
        let code = encode_xml_for_test(SAMPLE).replace('-', "+").replace('_', "/");
        assert!(decode_build_code(&code).is_ok());
    }

    #[test]
    fn missing_padding_accepted() {
        let code = encode_xml_for_test(SAMPLE);
        assert!(decode_build_code(code.trim_end_matches('=')).is_ok());
    }

    #[test]
    fn link_rejected() {
        assert!(matches!(decode_build_code("https://pobb.in/abc"), Err(PobError::IsLink)));
        assert!(matches!(decode_build_code("pobb.in/abc"), Err(PobError::IsLink)));
        assert!(matches!(decode_build_code("www.pathofexile.com/x"), Err(PobError::IsLink)));
        assert!(matches!(decode_build_code("poe.ninja/pob/abc"), Err(PobError::IsLink)));
    }

    #[test]
    fn garbage_rejected() {
        assert!(matches!(decode_build_code("not a code!!"), Err(PobError::InvalidCode)));
        assert!(matches!(decode_build_code(""), Err(PobError::InvalidCode)));
    }

    #[test]
    fn ascendancy_none() {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch" ascendClassName="None"/><Tree><Spec title="" treeVersion="3_30" nodes=""/></Tree></PathOfBuilding>"#;
        let b = decode_build_code(&encode_xml_for_test(xml)).unwrap();
        assert_eq!(b.ascendancy, None);
        assert!(b.specs[0].nodes.is_empty());
        let xml2 = r#"<PathOfBuilding><Build level="1" className="Witch"/><Tree><Spec treeVersion="3_30" nodes="1"/></Tree></PathOfBuilding>"#;
        assert_eq!(decode_build_code(&encode_xml_for_test(xml2)).unwrap().ascendancy, None);
    }

    #[test]
    fn duplicate_nodes_merged() {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch"/><Tree><Spec treeVersion="3_30" nodes="5,3,5"/></Tree></PathOfBuilding>"#;
        assert_eq!(decode_build_code(&encode_xml_for_test(xml)).unwrap().specs[0].nodes, vec![5, 3]);
    }

    #[test]
    fn not_a_build_xml_is_error() {
        assert!(matches!(decode_build_code(&encode_xml_for_test("<Foo/>")), Err(PobError::Xml(_))));
    }

    const FULL: &str = include_str!("../tests/fixtures/full.xml");

    #[test]
    fn items_parsed() {
        let b = decode_build_code(&encode_xml_for_test(FULL)).unwrap();
        assert_eq!(b.items.len(), 3);
        let body = b.items.iter().find(|i| i.id == 1).unwrap();
        assert_eq!(body.name, "Doom Shell");
        assert_eq!(body.explicits.len(), 3);
    }

    #[test]
    fn item_sets_and_slots() {
        let b = decode_build_code(&encode_xml_for_test(FULL)).unwrap();
        assert_eq!(b.item_sets.len(), 2);
        assert_eq!(b.item_sets[0].title, "Leveling");
        assert_eq!(b.item_sets[0].slots, vec![("Body Armour".to_string(), 2)]);
        assert_eq!(b.item_sets[1].slots, vec![("Body Armour".to_string(), 1)]);
    }

    #[test]
    fn skill_sets_and_main_gem() {
        let b = decode_build_code(&encode_xml_for_test(FULL)).unwrap();
        assert_eq!(b.skill_sets.len(), 2);
        let end = &b.skill_sets[1];
        assert_eq!(end.title, "Endgame");
        assert_eq!(end.groups.len(), 2);
        let g = &end.groups[0];
        assert_eq!(g.slot.as_deref(), Some("Body Armour"));
        assert_eq!(g.label.as_deref(), Some("Main"));
        assert_eq!(g.main_active, 1);
        assert_eq!(g.gems[0].name, "Cold Snap");
        assert_eq!((g.gems[0].level, g.gems[0].quality), (21, 20));
        assert!(!end.groups[1].enabled);
    }

    #[test]
    fn legacy_skills_without_skillset() {
        let b = decode_build_code(&encode_xml_for_test(include_str!("../tests/fixtures/legacy_skills.xml"))).unwrap();
        assert_eq!(b.skill_sets.len(), 1);
        assert_eq!(b.skill_sets[0].title, "Default");
        assert_eq!(b.skill_sets[0].groups[0].gems[0].name, "Freezing Pulse");
    }

    #[test]
    fn jewel_sockets_of_active_spec() {
        let b = decode_build_code(&encode_xml_for_test(FULL)).unwrap();
        assert_eq!(b.jewel_sockets, vec![(26725, 3)]);
    }

    #[test]
    #[ignore]
    fn real_code() {
        let code = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/real.txt")).unwrap();
        let b = decode_build_code(&code).unwrap();
        assert!(!b.specs.is_empty());
    }

    #[test]
    fn set_titles_strip_color_codes_and_tags() {
        let xml = r#"<PathOfBuilding><Build level="1" className="Witch"/><Skills><SkillSet title="^4Level 1-30 {1}"/></Skills><Tree><Spec title="^2Lvl ^x88FF00Act 1 {1,2}" treeVersion="3_30" nodes=""/><Spec title="{3}Endgame" treeVersion="3_30" nodes=""/></Tree><Items><ItemSet title="^1^2Early Game {1}"/></Items></PathOfBuilding>"#;
        let b = decode_build_code(&encode_xml_for_test(xml)).unwrap();
        assert_eq!(b.specs[0].title, "Lvl Act 1");
        assert_eq!(b.specs[1].title, "Endgame");
        assert_eq!(b.item_sets[0].title, "Early Game");
        assert_eq!(b.skill_sets[0].title, "Level 1-30");
    }
}
