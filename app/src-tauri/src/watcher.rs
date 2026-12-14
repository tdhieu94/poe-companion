//! Follows Client.txt and tells the overlay when the character levels up.
use crate::commands::current_client_txt;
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
                let LogEvent::LevelUp { character, level, .. } = ev;
                *state.last_level.lock().unwrap() = Some((character.clone(), level));
                let payload = {
                    let store = state.store.lock().unwrap();
                    level_up_payload(&store, &character, level)
                };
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

pub fn level_up_payload(store: &PlanStore, character: &str, level: u32) -> Option<LevelUpPayload> {
    let plan = select_plan(store, character)?;
    Some(LevelUpPayload {
        character: character.to_string(),
        level,
        plan_id: plan.id,
        steps: store.next_steps(plan.id, 3).ok()?,
        next_notable: store.points_to_next_notable(plan.id).ok().flatten(),
    })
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
}
