use crate::settings::{resolve_client_txt, Settings, DEFAULT_CLIENT_TXT};
use crate::AppState;
use passive_tree::{build_plan, render_svg, PassiveTree};
use plan_store::StoredPlan;
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub fn import_build(state: State<AppState>, code: String, title: String, character: Option<String>) -> R<StoredPlan> {
    let build = pob::decode_build_code(&code).map_err(err)?;
    let plan = build_plan(PassiveTree::bundled(), &build);
    let character = character.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
    let title = if title.trim().is_empty() { format!("{} lv {}", build.class_name, build.level) } else { title };
    let store = state.store.lock().unwrap();
    let id = store.save(&title, character.as_deref(), &plan).map_err(err)?;
    store.get(id).map_err(err)?.ok_or_else(|| "không lưu được kế hoạch".into())
}

/// The plan the main window shows: the newest active one.
#[tauri::command]
pub fn get_active_plan(state: State<AppState>) -> R<Option<StoredPlan>> {
    state.store.lock().unwrap().latest_active().map_err(err)
}

#[tauri::command]
pub fn set_step_done(state: State<AppState>, plan_id: i64, index: usize, done: bool) -> R<()> {
    state.store.lock().unwrap().set_done(plan_id, index, done).map_err(err)
}

#[tauri::command]
pub fn tree_svg(state: State<AppState>, plan_id: i64) -> R<String> {
    let store = state.store.lock().unwrap();
    let p = store.get(plan_id).map_err(err)?.ok_or("không thấy kế hoạch")?;
    let next: Vec<u32> = store.next_steps(plan_id, 3).map_err(err)?.into_iter().map(|(_, s)| s.node_id).collect();
    Ok(render_svg(PassiveTree::bundled(), &p.plan, &p.done, &next, 320))
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_settings(state: State<AppState>, s: Settings) -> R<()> {
    s.save(&state.settings_path).map_err(err)?;
    *state.settings.lock().unwrap() = s;
    Ok(())
}

#[derive(Serialize)]
pub struct ClientTxtStatus {
    pub path: String,
    pub exists: bool,
}

pub fn current_client_txt(state: &AppState) -> PathBuf {
    let defaults: Vec<PathBuf> = DEFAULT_CLIENT_TXT.iter().map(PathBuf::from).collect();
    resolve_client_txt(state.settings.lock().unwrap().client_txt.as_deref(), &defaults)
}

#[tauri::command]
pub fn client_txt_status(state: State<AppState>) -> ClientTxtStatus {
    let p = current_client_txt(&state);
    ClientTxtStatus { exists: p.exists(), path: p.display().to_string() }
}

/// Stat lines of tree nodes, for the overlay's one-line descriptions.
#[tauri::command]
pub fn node_stats(ids: Vec<u32>) -> Vec<Vec<String>> {
    let t = PassiveTree::bundled();
    ids.iter().map(|id| t.nodes.get(id).map(|n| n.stats.clone()).unwrap_or_default()).collect()
}

/// What the overlay should show right now for the last character seen in
/// the log: fresh next steps of that character's current plan, or nothing.
#[tauri::command]
pub fn overlay_state(state: State<AppState>) -> Option<crate::watcher::LevelUpPayload> {
    let (character, level) = state.last_level.lock().unwrap().clone()?;
    let store = state.store.lock().unwrap();
    crate::watcher::level_up_payload(&store, &character, level)
}
