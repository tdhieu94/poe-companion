//! Turns a guide's PoB into per-stage suggestions: passives, gems, gear, jewels.
use crate::{build_stages, classify, BuildProfile, Defense, GemDb, ModRole, Stage, StageRule};
use passive_tree::{build_plan, PassiveTree, Plan};
use pob::{Item, PobBuild, Rarity, SkillGroup};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GuideItem {
    pub rarity: Rarity,
    pub name: String,
    pub base: String,
    pub core: Vec<String>,
    pub support: Vec<String>,
    pub implicits: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GearSlot { pub slot: String, pub item: GuideItem }

#[derive(Debug, Clone, Serialize)]
pub struct GuideStage {
    pub stage: Stage,
    pub gems: Vec<SkillGroup>,
    pub main_skill: Option<String>,
    pub gear: Vec<GearSlot>,
    pub jewels: Vec<GuideItem>,
    /// Hints for this stage, e.g. when the main skill or a unique becomes usable.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildGuide { pub entry_id: String, pub plan: Plan, pub stages: Vec<GuideStage> }

pub fn make_guide(entry_id: &str, build: &PobBuild, rules: &[StageRule], defense: Defense) -> BuildGuide {
    make_guide_with_hint(entry_id, build, rules, defense, None)
}

/// Like `make_guide`; `main_hint` (e.g. the catalog's main skill) picks the
/// main group when one of its gems contains it.
pub fn make_guide_with_hint(
    entry_id: &str,
    build: &PobBuild,
    rules: &[StageRule],
    defense: Defense,
    main_hint: Option<&str>,
) -> BuildGuide {
    let db = GemDb::bundled();
    let plan = build_plan(PassiveTree::bundled(), build);
    // A single set (e.g. a poe.ninja character) only shows the endgame:
    // spread it over leveling stages, each with what is usable by then.
    let leveling = rules.is_empty() && build.specs.len() <= 1 && build.item_sets.len() <= 1 && build.skill_sets.len() <= 1;
    let stages = if leveling { leveling_stages(build) } else { build_stages(build, rules).into_iter().map(|s| (s, None)).collect() };
    let final_main = build
        .skill_sets
        .first()
        .and_then(|s| main_profile(db, &s.groups, defense, main_hint).0)
        .filter(|_| leveling);
    let last = stages.len().saturating_sub(1);
    let out = stages
        .into_iter()
        .enumerate()
        .map(|(i, (stage, links))| {
            let mut notes = Vec::new();
            let mut gems: Vec<SkillGroup> = stage
                .skill_set_index
                .and_then(|k| build.skill_sets.get(k))
                .map(|s| s.groups.clone())
                .unwrap_or_default();
            if let Some(links) = links {
                gems = usable_groups(db, &gems, stage.to_level, links);
                if let Some(m) = &final_main {
                    if let Some(lv) = db.level(m).filter(|lv| *lv > stage.to_level) {
                        notes.push(format!("Skill chính {m} dùng được từ cấp {lv}; trước đó dùng các skill bên dưới."));
                    }
                }
            }
            let (main_skill, profile) = main_profile(db, &gems, defense, main_hint);
            let gear = stage
                .item_set_index
                .and_then(|k| build.item_sets.get(k))
                .map(|set| {
                    set.slots
                        .iter()
                        .filter(|(slot, _)| !slot.starts_with("Flask"))
                        .filter_map(|(slot, id)| {
                            let it = build.items.iter().find(|it| it.id == *id)?;
                            if links.is_some() && matches!(it.rarity, Rarity::Unique | Rarity::Relic) {
                                if let Some(lv) = it.level_req.filter(|lv| *lv > stage.to_level) {
                                    notes.push(format!("{} ({slot}): dùng được từ cấp {lv}.", it.name));
                                    return None;
                                }
                            }
                            Some(GearSlot { slot: slot.clone(), item: guide_item(it, &profile) })
                        })
                        .collect()
                })
                .unwrap_or_default();
            // PoB keeps jewel sockets for the active (endgame) tree only.
            let jewels = if i == last {
                build
                    .jewel_sockets
                    .iter()
                    .filter_map(|(_, id)| build.items.iter().find(|it| it.id == *id))
                    .map(|it| guide_item(it, &profile))
                    .collect()
            } else {
                vec![]
            };
            GuideStage { stage, gems, main_skill, gear, jewels, notes }
        })
        .collect();
    BuildGuide { entry_id: entry_id.to_string(), plan, stages: out }
}

/// Leveling stages for a single-set build, with the most linked sockets
/// one can expect by then. Stages from `build_stages` carry no link cap.
const LEVELING: [(u32, u32, &str, usize); 7] = [
    (1, 12, "Act 1–2", 3),
    (13, 30, "Act 3–5", 4),
    (31, 45, "Act 6–8", 4),
    (46, 60, "Act 9–10", 4),
    (61, 75, "Map đầu", 5),
    (76, 90, "Map", 6),
    (91, 100, "Cuối game", 6),
];

fn leveling_stages(build: &PobBuild) -> Vec<(Stage, Option<usize>)> {
    let first = |n: usize| (n > 0).then_some(0);
    LEVELING
        .iter()
        .map(|&(from, to, title, links)| {
            let stage = Stage {
                title: title.to_string(),
                from_level: from,
                to_level: to,
                spec_index: first(build.specs.len()),
                item_set_index: first(build.item_sets.len()),
                skill_set_index: first(build.skill_sets.len()),
            };
            (stage, Some(links))
        })
        .collect()
}

/// The groups' gems usable at `level` (unknown gems kept), at most `links`
/// per group (active gems first), dropping groups left without an active gem.
fn usable_groups(db: &GemDb, groups: &[SkillGroup], level: u32, links: usize) -> Vec<SkillGroup> {
    let is_support = |name: &str| db.get(name).map(|g| g.support).unwrap_or(false);
    groups
        .iter()
        .filter_map(|g| {
            let ok: Vec<&pob::Gem> = g.gems.iter().filter(|x| db.level(&x.name).is_none_or(|lv| lv <= level)).collect();
            let actives = ok.iter().filter(|x| !is_support(&x.name)).count();
            if actives == 0 {
                return None;
            }
            let mut room = links.saturating_sub(actives);
            let gems: Vec<pob::Gem> = ok
                .into_iter()
                .filter(|x| {
                    if !is_support(&x.name) {
                        return true;
                    }
                    let keep = room > 0;
                    room = room.saturating_sub(1);
                    keep
                })
                .cloned()
                .collect();
            Some(SkillGroup { main_active: g.main_active.min(actives).max(1), gems, ..g.clone() })
        })
        .collect()
}

/// Tags of skills that support a build rather than deal its damage.
/// Skills used to hold gear or buffs rather than to deal the build's damage.
const UTILITY_SKILLS: [&str; 1] = ["animate guardian"];
const UTILITY_TAGS: [&str; 10] = ["aura", "curse", "mark", "herald", "guard", "banner", "warcry", "movement", "travel", "blink"];

/// Main skill group: the enabled group whose gem contains `hint`, else the
/// enabled non-utility group with the most supports (first on ties). Main skill
/// is its `main_active`-th active gem; the profile uses that gem and the supports.
fn main_profile<'a>(db: &GemDb, groups: &'a [SkillGroup], defense: Defense, hint: Option<&str>) -> (Option<String>, BuildProfile) {
    let is_support = |name: &str| db.get(name).map(|g| g.support).unwrap_or(false);
    let is_utility = |name: &str| {
        UTILITY_SKILLS.contains(&name.to_lowercase().as_str())
            || db.get(name).is_some_and(|g| g.tags.iter().any(|t| UTILITY_TAGS.contains(&t.as_str())))
    };
    let live: Vec<&SkillGroup> = groups.iter().filter(|g| g.enabled && !g.gems.is_empty()).collect();
    let hint = hint.map(str::to_lowercase).filter(|h| !h.is_empty());
    let by_hint = hint.as_ref().and_then(|h| {
        live.iter().copied().find(|g| g.gems.iter().any(|x| x.enabled && !is_support(&x.name) && x.name.to_lowercase().contains(h)))
    });
    let supports = |g: &SkillGroup| g.gems.iter().filter(|x| x.enabled && is_support(&x.name)).count();
    let best = |pool: Vec<&'a SkillGroup>| -> Option<&'a SkillGroup> {
        let mut top: Option<&SkillGroup> = None;
        for g in pool {
            if top.map_or(true, |t| supports(g) > supports(t)) {
                top = Some(g);
            }
        }
        top
    };
    let damage: Vec<&SkillGroup> =
        live.iter().copied().filter(|g| g.gems.iter().any(|x| !is_support(&x.name) && !is_utility(&x.name))).collect();
    let group = by_hint.or_else(|| best(damage)).or_else(|| best(live.clone()));
    let Some(group) = group else {
        return (None, BuildProfile::from_main_skill(&[], defense));
    };
    let actives: Vec<&pob::Gem> = group.gems.iter().filter(|g| !is_support(&g.name)).collect();
    let hinted = hint.as_ref().and_then(|h| actives.iter().find(|g| g.name.to_lowercase().contains(h)));
    let main = hinted
        .or(actives.get(group.main_active.saturating_sub(1)))
        .or(actives.first())
        .map(|g| g.name.clone())
        .or_else(|| group.gems.first().map(|g| g.name.clone()));
    let infos: Vec<_> = group
        .gems
        .iter()
        .filter(|g| Some(&g.name) == main.as_ref() || is_support(&g.name))
        .filter_map(|g| db.get(&g.name))
        .collect();
    (main, BuildProfile::from_main_skill(&infos, defense))
}

fn guide_item(it: &Item, p: &BuildProfile) -> GuideItem {
    let (mut core, mut support) = (vec![], vec![]);
    for m in &it.explicits {
        match classify(&m.text, p) {
            ModRole::Core => core.push(m.text.clone()),
            ModRole::Support => support.push(m.text.clone()),
        }
    }
    GuideItem {
        rarity: it.rarity,
        name: it.name.clone(),
        base: it.base.clone(),
        core,
        support,
        implicits: it.implicits.iter().map(|m| m.text.clone()).collect(),
    }
}
