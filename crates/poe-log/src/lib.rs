//! Reads Path of Exile's `Client.txt` log. Display-only: never touches the game process.
mod parse;
mod tail;

pub use parse::{parse_line, LogEvent};
pub use tail::{last_level_up, LogTailer};
