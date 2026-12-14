//! Follows Client.txt and tells the overlay when the character levels up.
use crate::commands::{current_client_txt, guide_for};
use build_guide::{stage_for_level, BuildGuide};
use crate::AppState;
use passive_tree::PlanStep;
use plan_store::{PlanStore, StoredPlan};
use poe_log::{LogEvent, LogTailer};
use serde::Serialize;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct LevelUpPayload {
    pub character: String,
    pub level: u32,
    pub plan_id: i64,
    pub steps: Vec<(usize, PlanStep)>,
    pub next_notable: Option<(String, usize)>,
    /// Name of the build stage this level just entered, if any.
    pub stage_changed: Option<String>,
    /// Main skill gem and its group's other gems for the new stage.
    pub gems: Vec<String>,
}

/// Polls Client.txt every 500 ms on its own thread. A changed path in the
/// settings starts a new tailer (at the end of that file).
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        let mut current: Option<(PathBuf, LogTailer)> = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let state = app.state::<AppState>();
            let path = current_client_txt(&state);
            if current.as_ref().map(|(p, _)| p != &path).unwrap_or(true) {
                current = Some((path.clone(), LogTailer::new(&path)));
                remember_last_character(&app, &state, &path);
            }
            let Some((_, tailer)) = current.as_mut() else { continue };
            let events = match tailer.poll() {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("Client.txt: {e}");
                    continue;
                }
            };
            for ev in events {
                let LogEvent::LevelUp { character, class, level } = ev;
                *state.last_level.lock().unwrap() = Some((character.clone(), level));
                let payload = {
                    let store = state.store.lock().unwrap();
                    if let Err(e) = store.see_character(&character, &class, level) {
                        eprintln!("save character: {e}");
                    }
                    level_up_payload(&store, &character, level).map(|mut p| {
                        let guide = guide_for(&store, &character);
                        (p.stage_changed, p.gems) = stage_hint(guide.as_ref(), level);
                        p
                    })
                };
                // New stage: refresh the loot filter if the player turned it on.
                if payload.as_ref().is_some_and(|p| p.stage_changed.is_some()) && state.settings.lock().unwrap().filter_on {
                    if let Ok(docs) = app.path().document_dir() {
                        match crate::filter::write_filter(&state, &docs, &character) {
                            Ok(f) => {
                                let _ = app.emit("filter-updated", f);
                            }
                            Err(e) => eprintln!("filter: {e}"),
                        }
                    }
                }
                // Lets the main window refresh its character list and stage.
                let _ = app.emit_to("main", "character-seen", character.clone());
                match payload {
                    Some(payload) => {
                        let _ = app.emit_to("overlay", "level-up", payload);
                        if let Some(w) = app.get_webview_window("overlay") {
                            let _ = w.show();
                        }
                    }
                    // Clears whatever the overlay showed for a previous character.
                    None => {
                        let _ = app.emit_to("overlay", "no-plan", character);
                    }
                }
            }
        }
    });
}

/// Every 90 s (and right away when the playing character changes), reads the
/// passives taken in game from the public profile and ticks the plan to match.
/// Only when an account name is set. Tells both windows when ticks changed.
pub fn spawn_passive_sync(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last: Option<(String, std::time::Instant)> = None;
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let state = app.state::<AppState>();
            if state.settings.lock().unwrap().account_name.trim().is_empty() {
                continue;
            }
            let Some((character, _)) = state.last_level.lock().unwrap().clone() else { continue };
            if !sync_due(last.as_ref().map(|(c, t)| (c.as_str(), t.elapsed())), &character) {
                continue;
            }
            last = Some((character.clone(), std::time::Instant::now()));
            match crate::commands::sync_character(&state, &character) {
                Ok(r) if r.ticked + r.unticked > 0 => {
                    let _ = app.emit("passives-synced", r);
                }
                Ok(_) => {}
                Err(e) => eprintln!("passive sync: {e}"),
            }
        }
    });
}

pub const SYNC_EVERY: Duration = Duration::from_secs(90);

/// True when no sync ran yet, the character changed, or the last one is old.
pub fn sync_due(last: Option<(&str, Duration)>, character: &str) -> bool {
    match last {
        None => true,
        Some((c, age)) => c != character || age >= SYNC_EVERY,
    }
}

/// Picks up the character from the newest level-up already in the log, so the
/// app knows who is playing without waiting for the next level-up.
fn remember_last_character(app: &AppHandle, state: &AppState, path: &std::path::Path) {
    let Some(LogEvent::LevelUp { character, class, level }) = poe_log::last_level_up(path) else { return };
    *state.last_level.lock().unwrap() = Some((character.clone(), level));
    if let Err(e) = state.store.lock().unwrap().see_character(&character, &class, level) {
        eprintln!("save character: {e}");
    }
    let _ = app.emit_to("main", "character-seen", character);
}

pub fn level_up_payload(store: &PlanStore, character: &str, level: u32) -> Option<LevelUpPayload> {
    let plan = select_plan(store, character)?;
    Some(LevelUpPayload {
        character: character.to_string(),
        level,
        plan_id: plan.id,
        steps: store.next_steps(plan.id, 3).ok()?,
        next_notable: store.points_to_next_notable(plan.id).ok().flatten(),
        stage_changed: None,
        gems: vec![],
    })
}

/// When `level` is the first level of a new stage of the chosen build: the
/// stage's name and the gems of its main skill group.
pub fn stage_hint(guide: Option<&BuildGuide>, level: u32) -> (Option<String>, Vec<String>) {
    let Some(g) = guide else { return (None, vec![]) };
    let stages: Vec<_> = g.stages.iter().map(|s| s.stage.clone()).collect();
    if level <= 1 || stage_for_level(&stages, level) == stage_for_level(&stages, level - 1) {
        return (None, vec![]);
    }
    let st = &g.stages[stage_for_level(&stages, level)];
    let mut gems: Vec<String> = st
        .gems
        .iter()
        .find(|grp| grp.gems.iter().any(|x| Some(&x.name) == st.main_skill.as_ref()))
        .map(|grp| grp.gems.iter().filter(|x| x.enabled).map(|x| x.name.clone()).collect())
        .unwrap_or_default();
    if let Some(i) = gems.iter().position(|g| Some(g) == st.main_skill.as_ref()) {
        let main = gems.remove(i);
        gems.insert(0, main);
    }
    (Some(st.stage.title.clone()), gems)
}

/// The plan to show for `character`: one bound to that name, otherwise the
/// one bound to no character. Never a plan bound to someone else.
pub fn select_plan(store: &PlanStore, character: &str) -> Option<StoredPlan> {
    match store.active_for(character) {
        Ok(Some(p)) => Some(p),
        _ => store.active_any().ok().flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use passive_tree::{NodeKind, Plan, PlanStep};
    use std::path::Path;

    fn plan() -> Plan {
        Plan {
            class_name: "Shadow".into(),
            steps: vec![PlanStep { node_id: 1, name: "a".into(), kind: NodeKind::Small, checkpoint: "x".into() }],
            ascendancy_steps: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn sync_due_on_start_new_character_or_after_interval() {
        assert!(sync_due(None, "A"));
        assert!(!sync_due(Some(("A", Duration::from_secs(10))), "A"));
        assert!(sync_due(Some(("A", Duration::from_secs(10))), "B"));
        assert!(sync_due(Some(("A", SYNC_EVERY)), "A"));
    }

    #[test]
    fn bound_plan_wins() {
        let s = PlanStore::open(Path::new(":memory:")).unwrap();
        s.save("Any", None, &plan()).unwrap();
        s.save("Mine", Some("Hieu"), &plan()).unwrap();
        assert_eq!(select_plan(&s, "Hieu").unwrap().title, "Mine");
    }

    #[test]
    fn unbound_plan_for_other_characters() {
        let s = PlanStore::open(Path::new(":memory:")).unwrap();
        s.save("Any", None, &plan()).unwrap();
        s.save("Mine", Some("Hieu"), &plan()).unwrap();
        assert_eq!(select_plan(&s, "Alt").unwrap().title, "Any");
    }

    #[test]
    fn payload_has_next_steps() {
        let s = PlanStore::open(Path::new(":memory:")).unwrap();
        let id = s.save("Mine", Some("Hieu"), &plan()).unwrap();
        let p = level_up_payload(&s, "Hieu", 12).unwrap();
        assert_eq!((p.plan_id, p.level, p.steps.len()), (id, 12, 1));
        assert!(level_up_payload(&s, "Alt", 3).is_none());
    }

    #[test]
    fn payload_follows_reimported_plan() {
        let s = PlanStore::open(Path::new(":memory:")).unwrap();
        s.save("Old", Some("Hieu"), &plan()).unwrap();
        let new = s.save("New", Some("Hieu"), &plan()).unwrap();
        assert_eq!(level_up_payload(&s, "Hieu", 5).unwrap().plan_id, new);
    }

    #[test]
    fn other_characters_plan_never_shown() {
        let s = PlanStore::open(Path::new(":memory:")).unwrap();
        s.save("Mine", Some("Hieu"), &plan()).unwrap();
        assert!(select_plan(&s, "Alt").is_none());
    }

    use build_guide::{BuildGuide, GuideStage, Stage};

    fn stage(title: &str, a: u32, b: u32, gems: &[&str]) -> GuideStage {
        GuideStage {
            stage: Stage { title: title.into(), from_level: a, to_level: b, spec_index: None, item_set_index: None, skill_set_index: None },
            gems: vec![pob::SkillGroup {
                slot: None,
                label: None,
                enabled: true,
                gems: gems.iter().map(|g| pob::Gem { name: g.to_string(), level: 1, quality: 0, enabled: true }).collect(),
                main_active: 1,
            }],
            main_skill: gems.first().map(|g| g.to_string()),
            gear: vec![],
            jewels: vec![],
            notes: vec![],
        }
    }

    fn guide() -> BuildGuide {
        BuildGuide {
            entry_id: "x".into(),
            plan: plan(),
            stages: vec![stage("Leveling", 1, 35, &["Frostbolt"]), stage("Đầu map", 36, 100, &["Cold Snap", "Hypothermia"])],
        }
    }

    #[test]
    fn stage_change_detected() {
        let (name, gems) = stage_hint(Some(&guide()), 36);
        assert_eq!(name.as_deref(), Some("Đầu map"));
        assert_eq!(gems, vec!["Cold Snap".to_string(), "Hypothermia".to_string()]);
    }

    #[test]
    fn no_stage_change_inside_stage() {
        assert_eq!(stage_hint(Some(&guide()), 37), (None, vec![]));
        assert_eq!(stage_hint(Some(&guide()), 2), (None, vec![]));
    }

    #[test]
    fn no_build_no_gem_hint() {
        assert_eq!(stage_hint(None, 36), (None, vec![]));
    }

    #[test]
    fn hint_puts_main_skill_first() {
        let mut g = guide();
        g.stages[1] = stage("Đầu map", 36, 100, &["Hypothermia", "Cold Snap"]);
        g.stages[1].main_skill = Some("Cold Snap".into());
        assert_eq!(stage_hint(Some(&g), 36).1, vec!["Cold Snap".to_string(), "Hypothermia".to_string()]);
    }
}
