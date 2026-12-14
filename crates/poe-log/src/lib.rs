//! Reads Path of Exile's `Client.txt` log. Display-only: never touches the game process.
mod parse;

pub use parse::{parse_line, LogEvent};
