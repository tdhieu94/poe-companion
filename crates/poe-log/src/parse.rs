use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum LogEvent {
    LevelUp { character: String, class: String, level: u32 },
}

/// Parses one `Client.txt` line. Only system messages (`] : ...`) count, so chat
/// lines that merely contain the same words (`] @From x: ...`, `] #x: ...`) are ignored.
pub fn parse_line(line: &str) -> Option<LogEvent> {
    static LEVEL: OnceLock<Regex> = OnceLock::new();
    let line = line.trim_end_matches(['\r', '\n']);
    let start = line.find("[INFO Client ")?;
    let rest = &line[start..];
    let msg = rest[rest.find(']')? + 1..].strip_prefix(" : ")?;
    let re = LEVEL.get_or_init(|| Regex::new(r"^(\S+) \(([^)]+)\) is now level (\d+)$").unwrap());
    let c = re.captures(msg)?;
    Some(LogEvent::LevelUp {
        character: c[1].to_string(),
        class: c[2].to_string(),
        level: c[3].parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lvl(c: &str, k: &str, l: u32) -> Option<LogEvent> {
        Some(LogEvent::LevelUp { character: c.into(), class: k.into(), level: l })
    }

    #[test]
    fn level_up() {
        let l = "2026/12/14 09:00:01 1234567 cffb0719 [INFO Client 9876] : Hieu (Shadow) is now level 12";
        assert_eq!(parse_line(l), lvl("Hieu", "Shadow", 12));
    }

    #[test]
    fn name_with_underscore_and_ascendancy() {
        assert_eq!(
            parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] : Hieu_Test (Trickster) is now level 40"),
            lvl("Hieu_Test", "Trickster", 40)
        );
    }

    #[test]
    fn chat_spoof_ignored() {
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] @From Abc: Hieu (Shadow) is now level 99"), None);
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] #Abc: Hieu (Shadow) is now level 99"), None);
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] $Abc: Hieu (Shadow) is now level 99"), None);
    }

    #[test]
    fn spoof_inside_chat_text_ignored() {
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] #Abc: x] : Hieu (Shadow) is now level 99"), None);
    }

    #[test]
    fn other_lines_ignored() {
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] : You have entered Lioneye's Watch."), None);
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn crlf_trimmed() {
        assert_eq!(parse_line("2026/12/14 09:00:01 1 a [INFO Client 1] : A (Shadow) is now level 2\r"), lvl("A", "Shadow", 2));
    }
}
