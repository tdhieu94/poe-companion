//! Build library: curated guides, their PoB data, and per-level suggestions.
mod classify;
mod fetch;
mod gems;

pub use classify::{classify, BuildProfile, Defense, ModRole};
pub use fetch::{download_url, fetch_code, validate_code, FetchError};
pub use gems::{GemDb, GemInfo};
