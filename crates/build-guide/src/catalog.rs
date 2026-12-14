//! The curated build library bundled with the app (`catalog/3_30.json`).
use crate::{Defense, StageRule};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style { LeagueStarter, Budget, Endgame }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub class: String,
    pub ascendancy: String,
    pub main_skill: String,
    pub style: Style,
    pub description: String,
    pub author: String,
    pub guide_url: String,
    pub pob_url: String,
    pub patch: String,
    pub defense: Defense,
    pub stages: Vec<StageRule>,
}

pub fn catalog() -> &'static [CatalogEntry] {
    static CAT: OnceLock<Vec<CatalogEntry>> = OnceLock::new();
    CAT.get_or_init(|| serde_json::from_str(include_str!("../catalog/3_30.json")).expect("bundled catalog valid"))
}

pub fn find_entry(id: &str) -> Option<&'static CatalogEntry> {
    catalog().iter().find(|e| e.id == id)
}
