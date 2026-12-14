use crate::parse::{parse_line, LogEvent};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// Follows `Client.txt` like `tail -f`, returning new events on each `poll`.
pub struct LogTailer {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

/// The newest level-up line anywhere in the log (read backwards from the end,
/// so a huge Client.txt costs only as much as it takes to find one), so the
/// app knows the current character as soon as it starts.
pub fn last_level_up(path: &std::path::Path) -> Option<LogEvent> {
    last_level_up_chunked(path, 1024 * 1024)
}

pub(crate) fn last_level_up_chunked(path: &std::path::Path, chunk: u64) -> Option<LogEvent> {
    let mut file = File::open(path).ok()?;
    let mut pos = file.metadata().ok()?.len();
    // Bytes after `pos` not yet scanned: the start of a line cut by the previous chunk edge.
    let mut tail: Vec<u8> = Vec::new();
    while pos > 0 {
        let start = pos.saturating_sub(chunk);
        let mut buf = vec![0u8; (pos - start) as usize];
        file.seek(SeekFrom::Start(start)).ok()?;
        file.read_exact(&mut buf).ok()?;
        buf.extend_from_slice(&tail);
        // Keep the first (possibly partial) line for the next round unless at file start.
        let cut = if start == 0 { 0 } else { buf.iter().position(|&b| b == b'\n').map(|i| i + 1).unwrap_or(buf.len()) };
        if let Some(ev) = String::from_utf8_lossy(&buf[cut..]).lines().rev().find_map(parse_line) {
            return Some(ev);
        }
        tail = buf[..cut].to_vec();
        pos = start;
    }
    None
}

impl LogTailer {
    /// Starts at the END of an existing file (history is not replayed).
    /// A file created after `new` is read from its beginning.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let offset = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Self { path, offset, partial: Vec::new() }
    }

    /// A missing file yields `Ok(vec![])`. A file that got shorter (the game
    /// truncated or replaced it) is read again from the start.
    pub fn poll(&mut self) -> std::io::Result<Vec<LogEvent>> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.offset = 0;
                self.partial.clear();
                return Ok(vec![]);
            }
            Err(e) => return Err(e),
        };
        let len = file.metadata()?.len();
        if len < self.offset {
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset {
            return Ok(vec![]);
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut buf = Vec::new();
        file.take(len - self.offset).read_to_end(&mut buf)?;
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);

        let mut events = Vec::new();
        let complete = match self.partial.iter().rposition(|&b| b == b'\n') {
            Some(i) => i + 1,
            None => return Ok(events),
        };
        for line in self.partial[..complete].split(|&b| b == b'\n') {
            if let Some(ev) = parse_line(&String::from_utf8_lossy(line)) {
                events.push(ev);
            }
        }
        self.partial.drain(..complete);
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write;

    const PREFIX: &str = "2026/12/14 09:00:01 1 a [INFO Client 1] : ";

    fn append(p: &std::path::Path, s: &str) {
        let mut f = OpenOptions::new().create(true).append(true).open(p).unwrap();
        f.write_all(s.as_bytes()).unwrap();
    }

    fn level(line: &str) -> String {
        format!("{PREFIX}A (Shadow) is now level {line}\n")
    }

    #[test]
    fn starts_at_end() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Client.txt");
        append(&p, &level("5"));
        let mut t = LogTailer::new(&p);
        assert!(t.poll().unwrap().is_empty());
        append(&p, &level("6"));
        let ev = t.poll().unwrap();
        assert_eq!(ev, vec![LogEvent::LevelUp { character: "A".into(), class: "Shadow".into(), level: 6 }]);
    }

    #[test]
    fn partial_line_buffered() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Client.txt");
        append(&p, "");
        let mut t = LogTailer::new(&p);
        t.poll().unwrap();
        append(&p, &format!("{PREFIX}A (Shadow) is now lev"));
        assert!(t.poll().unwrap().is_empty());
        append(&p, "el 3\n");
        let ev = t.poll().unwrap();
        assert_eq!(ev.len(), 1);
        assert!(matches!(ev[0], LogEvent::LevelUp { level: 3, .. }));
        assert!(t.poll().unwrap().is_empty());
    }

    #[test]
    fn truncation_resets() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Client.txt");
        append(&p, &"x".repeat(500));
        append(&p, "\n");
        let mut t = LogTailer::new(&p);
        t.poll().unwrap();
        std::fs::write(&p, level("7")).unwrap();
        let ev = t.poll().unwrap();
        assert_eq!(ev.len(), 1);
        assert!(matches!(ev[0], LogEvent::LevelUp { level: 7, .. }));
    }

    #[test]
    fn missing_file_ok() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Client.txt");
        let mut t = LogTailer::new(&p);
        assert!(t.poll().unwrap().is_empty());
        append(&p, &level("2"));
        assert_eq!(t.poll().unwrap().len(), 1);
    }

    #[test]
    fn non_utf8_bytes_tolerated() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("Client.txt");
        append(&p, "");
        let mut t = LogTailer::new(&p);
        t.poll().unwrap();
        let mut f = OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"junk \xFF\xFE line\n").unwrap();
        append(&p, &level("9"));
        assert_eq!(t.poll().unwrap().len(), 1);
    }

    #[test]
    fn last_level_up_finds_newest() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Client.txt");
        append(&p, &format!("{PREFIX}Old (Witch) is now level 5\n"));
        append(&p, &format!("{PREFIX}Hieu (Marauder) is now level 31\n"));
        append(&p, &format!("{PREFIX}You have entered Lioneye's Watch.\n"));
        let ev = last_level_up(&p).unwrap();
        assert_eq!(ev, LogEvent::LevelUp { character: "Hieu".into(), class: "Marauder".into(), level: 31 });
    }

    #[test]
    fn last_level_up_none_without_file_or_line() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Client.txt");
        assert!(last_level_up(&p).is_none());
        append(&p, &format!("{PREFIX}You have entered town.\n"));
        assert!(last_level_up(&p).is_none());
    }

    #[test]
    fn last_level_up_far_back_and_split_across_chunks() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("Client.txt");
        append(&p, &format!("{PREFIX}Hieu (Juggernaut) is now level 92\n"));
        for _ in 0..500 {
            append(&p, &format!("{PREFIX}You have entered Karui Shores.\n"));
        }
        // Small chunks so the level-up line is many chunks back and split by a chunk edge.
        for chunk in [7, 64, 1000] {
            let ev = last_level_up_chunked(&p, chunk).unwrap();
            assert_eq!(ev, LogEvent::LevelUp { character: "Hieu".into(), class: "Juggernaut".into(), level: 92 });
        }
    }
}
