//! Build library: curated guides, their PoB data, and per-level suggestions.
mod fetch;
mod gems;

pub use fetch::{download_url, fetch_code, validate_code, FetchError};
pub use gems::{GemDb, GemInfo};
