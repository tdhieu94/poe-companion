use crate::settings::{default_client_txt, resolve_client_txt, Settings};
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
    let defaults = default_client_txt();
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

// ---- Build library ----

use build_guide::{catalog, parse_build_input, BuildInput, fetch_code, make_guide, make_guide_with_hint, stage_for_level, BuildGuide, CatalogEntry, Defense, Style};
use plan_store::PlanStore;

/// Bundled catalog plus builds the user added by link.
pub fn all_entries(store: &PlanStore) -> Vec<CatalogEntry> {
    let mut v = catalog().to_vec();
    for j in store.custom_builds().unwrap_or_default() {
        if let Ok(e) = serde_json::from_str::<CatalogEntry>(&j) {
            v.push(e);
        }
    }
    v
}

/// The guide for the build `character` follows, from the cached PoB code.
pub fn guide_for(store: &PlanStore, character: &str) -> Option<BuildGuide> {
    let id = store.chosen_build(character).ok()??;
    let entry = all_entries(store).into_iter().find(|e| e.id == id)?;
    let code = store.cached_pob(&entry.pob_url).ok()??;
    let build = pob::decode_build_code(&code).ok()?;
    Some(make_guide_with_hint(&entry.id, &build, &entry.stages, entry.defense, Some(&entry.main_skill)))
}

/// Downloads the PoB code (without holding the store lock) and caches it.
/// Uses the cached copy unless `refresh`; on a failed download falls back to it.
fn load_code(state: &AppState, url: &str, refresh: bool) -> R<String> {
    let cached = state.store.lock().unwrap().cached_pob(url).map_err(err)?;
    if let (Some(c), false) = (&cached, refresh) {
        return Ok(c.clone());
    }
    match fetch_code(url) {
        Ok(code) => {
            state.store.lock().unwrap().cache_pob(url, &code).map_err(err)?;
            Ok(code)
        }
        Err(e) if refresh => Err(err(e)),
        Err(e) => cached.ok_or_else(|| err(e)),
    }
}

#[tauri::command]
pub fn list_catalog(state: State<AppState>) -> Vec<CatalogEntry> {
    all_entries(&state.store.lock().unwrap())
}

#[tauri::command]
pub fn list_characters(state: State<AppState>) -> R<Vec<(String, String, u32)>> {
    state.store.lock().unwrap().characters().map_err(err)
}

fn apply_build(state: &AppState, character: &str, entry_id: &str, refresh: bool) -> R<BuildGuide> {
    let entry = all_entries(&state.store.lock().unwrap())
        .into_iter()
        .find(|e| e.id == entry_id)
        .ok_or("Không thấy build này trong thư viện")?;
    let code = load_code(state, &entry.pob_url, refresh)?;
    let build = pob::decode_build_code(&code).map_err(err)?;
    let guide = make_guide_with_hint(&entry.id, &build, &entry.stages, entry.defense, Some(&entry.main_skill));
    let store = state.store.lock().unwrap();
    store.choose_build(character, &entry.id).map_err(err)?;
    store.save_if_changed(&entry.name, character, &guide.plan).map_err(err)?;
    Ok(guide)
}

// async: runs off the main thread, so a slow download never freezes the windows.
#[tauri::command(async)]
pub fn choose_build(state: State<AppState>, character: String, entry_id: String) -> R<BuildGuide> {
    apply_build(&state, character.trim(), &entry_id, false)
}

/// Downloads the chosen build again, ignoring the cache.
// async: runs off the main thread, so a slow download never freezes the windows.
#[tauri::command(async)]
pub fn refresh_build(state: State<AppState>, character: String) -> R<BuildGuide> {
    let character = character.trim();
    let id = state.store.lock().unwrap().chosen_build(character).map_err(err)?.ok_or("Nhân vật này chưa chọn build")?;
    apply_build(&state, character, &id, true)
}

#[derive(Serialize)]
pub struct GuideView {
    pub guide: BuildGuide,
    pub stage: usize,
    pub level: u32,
}

#[tauri::command]
pub fn get_guide(state: State<AppState>, character: String) -> R<Option<GuideView>> {
    let character = character.trim();
    let store = state.store.lock().unwrap();
    let Some(guide) = guide_for(&store, character) else { return Ok(None) };
    let level = store.characters().map_err(err)?.into_iter().find(|c| c.0 == character).map(|c| c.2).unwrap_or(1);
    let stage = stage_for_level(&guide.stages.iter().map(|s| s.stage.clone()).collect::<Vec<_>>(), level);
    Ok(Some(GuideView { guide, stage, level }))
}

/// Adds a build from a PoB link (pobb.in, pob.codes, poe.ninja, pastebin) or
/// a pasted PoB code to the user's own library; with `character`, also makes
/// it that character's build.
// async: runs off the main thread, so a slow download never freezes the windows.
#[tauri::command(async)]
pub fn add_build_link(state: State<AppState>, link: String, character: Option<String>) -> R<CatalogEntry> {
    add_build(&state, &link, character.as_deref())
}

pub fn add_build(state: &AppState, link: &str, character: Option<&str>) -> R<CatalogEntry> {
    let input = parse_build_input(link).map_err(|_| "Không nhận ra link hoặc mã Path of Building này")?;
    let (key, code) = match input {
        BuildInput::Link(url) => {
            let code = load_code(state, &url, true)?;
            (url, code)
        }
        BuildInput::Code { key, code } => {
            state.store.lock().unwrap().cache_pob(&key, &code).map_err(err)?;
            (key, code)
        }
    };
    let build = pob::decode_build_code(&code).map_err(err)?;
    let guide = make_guide("", &build, &[], Defense::Life);
    let main = guide.stages.last().and_then(|s| s.main_skill.clone()).unwrap_or_default();
    let asc = build.ascendancy.clone().unwrap_or_default();
    let id = format!("link-{}", key.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>());
    let is_link = !key.starts_with("code:");
    let entry = CatalogEntry {
        id: id.clone(),
        name: format!("{main} {}", if asc.is_empty() { &build.class_name } else { &asc }).trim().to_string(),
        class: build.class_name.clone(),
        ascendancy: asc,
        main_skill: main,
        style: Style::Endgame,
        description: if is_link { "Build bạn tự thêm từ link.".into() } else { "Build bạn tự thêm từ mã PoB.".into() },
        author: String::new(),
        guide_url: if is_link { key.clone() } else { String::new() },
        pob_url: key,
        patch: "3.30".into(),
        defense: Defense::Life,
        stages: vec![],
    };
    let json = serde_json::to_string(&entry).map_err(err)?;
    state.store.lock().unwrap().add_custom_build(&id, &json).map_err(err)?;
    if let Some(c) = character.map(str::trim).filter(|c| !c.is_empty()) {
        apply_build(state, c, &id, false)?;
    }
    Ok(entry)
}

/// poe.ninja's league slug for the build list; update with the catalog each league (3.30 = Covens of Umbra).
const NINJA_LEAGUE: &str = "covens";

pub fn ninja_builds_url(class: Option<&str>) -> String {
    let base = format!("https://poe.ninja/poe1/builds/{NINJA_LEAGUE}");
    match class.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => format!("{base}?class={}", c.replace(' ', "%20")),
        None => base,
    }
}

/// Opens poe.ninja's build list (filtered to `class`, a class or ascendancy
/// name) in its own window: just a browser view, the app reads nothing from it.
// async: building a window inside a sync command deadlocks on Windows
// (the window waits for the main thread, which is running this command).
#[tauri::command(async)]
pub fn open_ninja_builds(app: tauri::AppHandle, state: State<AppState>, class: Option<String>, character: Option<String>) -> R<()> {
    use tauri::Manager;
    *state.ninja_for.lock().unwrap() = character.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
    let url: tauri::Url = ninja_builds_url(class.as_deref()).parse().map_err(err)?;
    if let Some(w) = app.get_webview_window("ninja") {
        w.navigate(url).map_err(err)?;
        let _ = w.unminimize();
        return w.set_focus().map_err(err);
    }
    tauri::WebviewWindowBuilder::new(&app, "ninja", tauri::WebviewUrl::External(url))
        .title("poe.ninja Builds")
        .initialization_script(crate::ninja::NINJA_JS)
        .inner_size(1200.0, 850.0)
        .build()
        .map_err(err)?;
    Ok(())
}

/// The passive plan saved for `character` when they chose a build.
#[tauri::command]
pub fn plan_for(state: State<AppState>, character: String) -> R<Option<StoredPlan>> {
    state.store.lock().unwrap().active_for(&character).map_err(err)
}

/// Adds a character by hand (when the log has no level-up line for it yet)
/// and makes it the one the overlay follows.
#[tauri::command]
pub fn add_character(state: State<AppState>, name: String, class: String, level: u32) -> R<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Nhập tên nhân vật".into());
    }
    let level = level.clamp(1, 100);
    state.store.lock().unwrap().see_character(name, &class, level).map_err(err)?;
    *state.last_level.lock().unwrap() = Some((name.to_string(), level));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ninja_url_filters_by_class() {
        assert_eq!(ninja_builds_url(None), "https://poe.ninja/poe1/builds/covens");
        assert_eq!(ninja_builds_url(Some("Juggernaut")), "https://poe.ninja/poe1/builds/covens?class=Juggernaut");
        assert_eq!(ninja_builds_url(Some(" ")), "https://poe.ninja/poe1/builds/covens");
    }
}

// ---- Passives taken in game (public profile) ----

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub character: String,
    pub ticked: usize,
    pub unticked: usize,
}

/// Reads the character's taken passives from its public profile and makes
/// the plan's ticks match. No network call while the store is locked.
pub fn sync_character(state: &AppState, character: &str) -> R<SyncResult> {
    let account = state.settings.lock().unwrap().account_name.trim().to_string();
    if account.is_empty() {
        return Err("Chưa nhập tên tài khoản PoE.".into());
    }
    let plan_id = {
        let store = state.store.lock().unwrap();
        crate::watcher::select_plan(&store, character).map(|p| p.id).ok_or("Nhân vật này chưa chọn build.")?
    };
    let taken = build_guide::account::fetch_allocated(&account, character)
        .map_err(|e| format!("Không đọc được cây passive ({e}). Hãy kiểm tra tên tài khoản và bỏ chọn \"Hide Characters\" trong Privacy Settings trên pathofexile.com."))?;
    let (ticked, unticked) = state.store.lock().unwrap().sync_allocated(plan_id, &taken).map_err(err)?;
    Ok(SyncResult { character: character.to_string(), ticked, unticked })
}

#[tauri::command(async)]
pub fn sync_passives(app: tauri::AppHandle, state: State<AppState>, character: String) -> R<SyncResult> {
    let r = sync_character(&state, &character)?;
    let _ = tauri::Emitter::emit(&app, "passives-synced", r.clone());
    Ok(r)
}

// ---- Highlight suggested gear in game (loot filter + search strings) ----

#[tauri::command]
pub fn make_filter(app: tauri::AppHandle, state: State<AppState>, character: String) -> R<crate::filter::FilterStatus> {
    use tauri::Manager;
    let docs = app.path().document_dir().map_err(err)?;
    crate::filter::write_filter(&state, &docs, character.trim())
}

// ---- Overlay: build guidance while playing ----

#[tauri::command]
pub fn gem_colours(names: Vec<String>) -> Vec<String> {
    let db = build_guide::GemDb::bundled();
    names.iter().map(|n| db.colour(n).to_string()).collect()
}

/// The current stage of the build the last character seen in the log follows.
#[tauri::command]
pub fn overlay_guide(state: State<AppState>) -> Option<build_guide::GuideStage> {
    let (character, level) = state.last_level.lock().unwrap().clone()?;
    let store = state.store.lock().unwrap();
    let guide = guide_for(&store, &character)?;
    let stages: Vec<_> = guide.stages.iter().map(|s| s.stage.clone()).collect();
    guide.stages.into_iter().nth(stage_for_level(&stages, level))
}

#[tauri::command]
pub fn close_overlay(app: tauri::AppHandle) {
    crate::set_interactive(&app, false);
}

/// Remembers where the player dragged the overlay.
#[tauri::command]
pub fn save_overlay_position(app: tauri::AppHandle, state: State<AppState>) -> R<()> {
    use tauri::Manager;
    let w = app.get_webview_window("overlay").ok_or("no overlay")?;
    let pos = w.outer_position().map_err(err)?.to_logical::<i32>(w.scale_factor().map_err(err)?);
    let mut s = state.settings.lock().unwrap();
    (s.overlay_x, s.overlay_y) = (pos.x, pos.y);
    s.save(&state.settings_path).map_err(err)
}

/// Prices pasted item text (the same text the game copies with Ctrl+C).
#[tauri::command(async)]
pub fn price_check(state: State<AppState>, text: String) -> R<crate::price::PriceResult> {
    let r = crate::price::check(&state, &text)?;
    Ok(crate::price::with_rare(&state, r))
}

/// Searches the trade site again for a rare with the filters the player
/// turned on or off.
#[tauri::command(async)]
pub fn rare_search(state: State<AppState>, text: String, filters: Vec<market::trade::Filter>) -> R<crate::price::RareResult> {
    crate::price::rare_search(&state, &text, Some(filters))
}

/// Opens the official trade site search in the app's own "trade" window
/// (sign in there once if the site asks; the window keeps its cookies).
// async: building a window inside a sync command deadlocks on Windows
// (the window waits for the main thread, which is running this command).
#[tauri::command(async)]
pub fn open_trade(app: tauri::AppHandle, url: String) -> R<()> {
    use tauri::Manager;
    if !url.starts_with("https://www.pathofexile.com/trade/") {
        return Err("Chỉ mở được trang trade chính thức".into());
    }
    let url: tauri::Url = url.parse().map_err(err)?;
    if let Some(w) = app.get_webview_window("trade") {
        w.navigate(url).map_err(err)?;
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(err);
    }
    tauri::WebviewWindowBuilder::new(&app, "trade", tauri::WebviewUrl::External(url))
        .title("Path of Exile Trade")
        .inner_size(1250.0, 900.0)
        .build()
        .map_err(err)?;
    Ok(())
}
