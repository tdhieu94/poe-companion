//! Build library: curated guides, their PoB data, and per-level suggestions.
pub mod account;
mod catalog;
mod classify;
mod fetch;
mod gems;
mod guide;
pub mod highlight;
mod stages;

pub use classify::{classify, BuildProfile, Defense, ModRole};
pub use fetch::{download_url, parse_build_input, BuildInput, fetch_code, validate_code, FetchError};
pub use gems::{GemDb, GemInfo};
pub use stages::{build_stages, stage_for_level, Stage, StageRule};
pub use catalog::{catalog, find_entry, CatalogEntry, Style};
pub use guide::{make_guide, make_guide_with_hint, BuildGuide, GearSlot, GuideItem, GuideStage};
