use build_guide::*;
use std::collections::HashSet;

const CLASSES: [&str; 7] = ["Witch", "Templar", "Duelist", "Ranger", "Marauder", "Shadow", "Scion"];

#[test]
fn catalog_valid() {
    let cat = catalog();
    assert!(cat.len() >= 12, "only {} builds", cat.len());
    let mut ids = HashSet::new();
    let mut classes = HashSet::new();
    for e in cat {
        assert!(ids.insert(e.id.clone()), "duplicate id {}", e.id);
        assert!(download_url(&e.pob_url).is_some(), "{}: unsupported pob_url", e.id);
        assert!(!e.stages.is_empty(), "{}: no stages", e.id);
        assert!(CLASSES.contains(&e.class.as_str()), "{}: class {}", e.id, e.class);
        assert!(e.guide_url.starts_with("https://"), "{}: guide_url", e.id);
        assert_eq!(e.patch, "3.30");
        classes.insert(e.class.clone());
    }
    assert_eq!(classes.len(), 7, "classes covered: {classes:?}");
}

fn fixture() -> pob::PobBuild {
    let xml = include_str!("../../pob/tests/fixtures/full.xml");
    pob::decode_build_code(&pob::encode_xml_for_test(xml)).unwrap()
}

#[test]
fn guide_from_fixture() {
    let rules = vec![
        StageRule { name: String::new(), title_match: "Leveling".into(), from_level: 1, to_level: 60 },
        StageRule { name: String::new(), title_match: "Endgame".into(), from_level: 61, to_level: 100 },
    ];
    let g = make_guide("x", &fixture(), &rules, Defense::Life);
    assert_eq!(g.entry_id, "x");
    assert_eq!(g.stages.len(), 2);
    let end = &g.stages[1];
    assert_eq!(end.main_skill.as_deref(), Some("Cold Snap"));
    assert_eq!(end.gems.len(), 2);
    // Flask slot dropped, empty slots dropped
    assert_eq!(end.gear.len(), 1);
    let body = &end.gear[0];
    assert_eq!(body.slot, "Body Armour");
    assert!(body.item.core.iter().any(|m| m.contains("maximum Life")), "{:?}", body.item);
    assert!(body.item.support.iter().any(|m| m.contains("Cold Resistance")), "{:?}", body.item);
    assert!(body.item.support.iter().any(|m| m.contains("Strength")));
    assert_eq!(body.item.implicits.len(), 1);
    assert_eq!(end.jewels.len(), 1);
    assert_eq!(end.jewels[0].name, "Gale Eye");
    assert!(end.jewels[0].core.iter().any(|m| m.contains("Cold Damage")));
    assert_eq!(g.stages[0].main_skill.as_deref(), Some("Frostbolt"));
    assert_eq!(g.stages[0].gear[0].item.name, "Tabula Rasa");
}

fn group(gems: &[&str]) -> pob::SkillGroup {
    pob::SkillGroup {
        slot: None,
        label: None,
        enabled: true,
        gems: gems.iter().map(|g| pob::Gem { name: g.to_string(), level: 1, quality: 0, enabled: true }).collect(),
        main_active: 1,
    }
}

fn with_groups(groups: Vec<pob::SkillGroup>) -> pob::PobBuild {
    let mut b = fixture();
    b.skill_sets = vec![pob::SkillSet { title: "Endgame".into(), groups }];
    b
}

#[test]
fn main_skill_prefers_hint() {
    let b = with_groups(vec![
        group(&["Cold Snap", "Hypothermia", "Elemental Focus", "Controlled Destruction"]),
        group(&["Boneshatter of Complex Trauma", "Ruthless"]),
    ]);
    let g = make_guide_with_hint("x", &b, &[], Defense::Life, Some("Boneshatter"));
    assert_eq!(g.stages.last().unwrap().main_skill.as_deref(), Some("Boneshatter of Complex Trauma"));
}

#[test]
fn main_skill_ignores_utility_groups() {
    let b = with_groups(vec![
        group(&["Cold Snap", "Hypothermia", "Elemental Focus"]),
        group(&["War Banner", "Enlighten", "Increased Duration", "Less Duration"]),
        group(&["Blood Rage", "Increased Duration", "Cast when Damage Taken"]),
    ]);
    let g = make_guide("x", &b, &[], Defense::Life);
    assert_eq!(g.stages.last().unwrap().main_skill.as_deref(), Some("Cold Snap"));
}

#[test]
fn animate_guardian_is_not_main_skill() {
    let b = with_groups(vec![
        group(&["Animate Guardian", "Minion Life", "Meat Shield"]),
        group(&["Cold Snap", "Hypothermia"]),
    ]);
    let g = make_guide("x", &b, &[], Defense::Life);
    assert_eq!(g.stages.last().unwrap().main_skill.as_deref(), Some("Cold Snap"));
}
