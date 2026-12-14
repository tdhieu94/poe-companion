//! Build library: curated guides, their PoB data, and per-level suggestions.
mod classify;
mod fetch;
mod gems;
mod stages;

pub use classify::{classify, BuildProfile, Defense, ModRole};
pub use fetch::{download_url, fetch_code, validate_code, FetchError};
pub use gems::{GemDb, GemInfo};
pub use stages::{build_stages, stage_for_level, Stage, StageRule};
