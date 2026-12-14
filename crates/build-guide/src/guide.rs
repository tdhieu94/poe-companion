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
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildGuide { pub entry_id: String, pub plan: Plan, pub stages: Vec<GuideStage> }

pub fn make_guide(entry_id: &str, build: &PobBuild, rules: &[StageRule], defense: Defense) -> BuildGuide {
    let db = GemDb::bundled();
    let plan = build_plan(PassiveTree::bundled(), build);
    let stages = build_stages(build, rules);
    let last = stages.len().saturating_sub(1);
    let out = stages
        .into_iter()
        .enumerate()
        .map(|(i, stage)| {
            let gems: Vec<SkillGroup> = stage
                .skill_set_index
                .and_then(|k| build.skill_sets.get(k))
                .map(|s| s.groups.clone())
                .unwrap_or_default();
            let (main_skill, profile) = main_profile(db, &gems, defense);
            let gear = stage
                .item_set_index
                .and_then(|k| build.item_sets.get(k))
                .map(|set| {
                    set.slots
                        .iter()
                        .filter(|(slot, _)| !slot.starts_with("Flask"))
                        .filter_map(|(slot, id)| {
                            let it = build.items.iter().find(|it| it.id == *id)?;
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
            GuideStage { stage, gems, main_skill, gear, jewels }
        })
        .collect();
    BuildGuide { entry_id: entry_id.to_string(), plan, stages: out }
}

/// Main skill: from the enabled group with the most gems, its `main_active`-th
/// active gem; the profile uses that gem and the supports in its group.
fn main_profile(db: &GemDb, groups: &[SkillGroup], defense: Defense) -> (Option<String>, BuildProfile) {
    let group = groups.iter().filter(|g| g.enabled && !g.gems.is_empty()).max_by_key(|g| g.gems.len());
    let Some(group) = group else {
        return (None, BuildProfile::from_main_skill(&[], defense));
    };
    let is_support = |name: &str| db.get(name).map(|g| g.support).unwrap_or(false);
    let actives: Vec<&pob::Gem> = group.gems.iter().filter(|g| !is_support(&g.name)).collect();
    let main = actives
        .get(group.main_active.saturating_sub(1))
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
