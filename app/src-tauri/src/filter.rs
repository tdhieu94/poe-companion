//! Writes the loot filter that highlights the current stage's suggested gear
//! and gems, on top of the filter the player already uses. The game only
//! reads the file; nothing is sent to the game.
use crate::commands::{all_entries, guide_for};
use crate::AppState;
use build_guide::highlight::{filter_rules, merge_filter, search_strings};
use build_guide::stage_for_level;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const OUR_FILTER: &str = "poe-companion.filter";

/// The game's settings and filters folder inside Documents.
pub fn poe_docs_dir(documents: &Path) -> PathBuf {
    documents.join("My Games").join("Path of Exile")
}

/// The filter chosen in the game's options (`item_filter=` in
/// production_Config.ini), unless it is ours or none.
pub fn chosen_filter(ini: &str) -> Option<String> {
    ini.lines()
        .filter_map(|l| l.trim().strip_prefix("item_filter="))
        .map(str::trim)
        .find(|v| !v.is_empty())
        .filter(|v| !v.eq_ignore_ascii_case(OUR_FILTER))
        .map(str::to_string)
}

#[derive(Debug, Clone, Serialize)]
pub struct FilterStatus {
    pub path: String,
    /// The player's own filter our rules were put on top of.
    pub base: Option<String>,
    pub stage: String,
    /// Search box strings for the stash and vendors.
    pub search: Vec<String>,
}

/// Builds and writes `poe-companion.filter` for `character`'s current stage.
pub fn write_filter(state: &AppState, documents: &Path, character: &str) -> Result<FilterStatus, String> {
    let dir = poe_docs_dir(documents);
    let (guide, level, name) = {
        let store = state.store.lock().unwrap();
        let guide = guide_for(&store, character).ok_or("Nhân vật này chưa chọn build.")?;
        let level = store.characters().unwrap_or_default().into_iter().find(|c| c.0 == character).map(|c| c.2).unwrap_or(1);
        let name = all_entries(&store).into_iter().find(|e| e.id == guide.entry_id).map(|e| e.name).unwrap_or_default();
        (guide, level, name)
    };
    let stages: Vec<_> = guide.stages.iter().map(|s| s.stage.clone()).collect();
    let st = guide.stages.get(stage_for_level(&stages, level)).ok_or("Build không có mốc nào.")?;

    // Remember the player's own filter; once they pick ours in game, keep using the remembered one.
    let ini = std::fs::read_to_string(dir.join("production_Config.ini")).unwrap_or_default();
    let base = {
        let mut s = state.settings.lock().unwrap();
        if let Some(f) = chosen_filter(&ini) {
            if s.base_filter.as_deref() != Some(f.as_str()) {
                s.base_filter = Some(f);
                let _ = s.save(&state.settings_path);
            }
        }
        s.filter_on = true;
        let _ = s.save(&state.settings_path);
        s.base_filter.clone()
    };
    let base_text = base.as_ref().and_then(|b| std::fs::read_to_string(dir.join(b)).ok());
    let text = merge_filter(&filter_rules(st, &name), base_text.as_deref());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(OUR_FILTER);
    std::fs::write(&path, text).map_err(|e| format!("Không ghi được {}: {e}", path.display()))?;
    Ok(FilterStatus {
        path: path.display().to_string(),
        base: base_text.and(base),
        stage: st.stage.title.clone(),
        search: search_strings(st),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_chosen_filter_but_not_ours() {
        let ini = "[UI]\nitem_filter=NeverSink's filter - 1-REGULAR.filter\nitem_filter_loaded_successfully=x\n";
        assert_eq!(chosen_filter(ini).as_deref(), Some("NeverSink's filter - 1-REGULAR.filter"));
        assert_eq!(chosen_filter("item_filter=poe-companion.filter"), None);
        assert_eq!(chosen_filter("item_filter=\n"), None);
        assert_eq!(chosen_filter(""), None);
    }

    #[test]
    fn docs_dir_is_under_my_games() {
        assert_eq!(poe_docs_dir(Path::new("D")), Path::new("D").join("My Games").join("Path of Exile"));
    }
}
