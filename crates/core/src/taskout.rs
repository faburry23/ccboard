//! A background task's output, for the tasks pane (additions.md 6, owner 2026-11-29; port
//! of the reference's `ui/tasks.py` `tail`): the last lines of the file Claude Code named
//! when the task started, or of the archive's copy once Claude Code deleted it.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Lines shown at most.
pub const TAIL_LINES: usize = 40;
/// Bytes read from the end of the file at most.
pub const TAIL_BYTES: u64 = 256 * 1024;

/// The last `TAIL_LINES` lines of `path`, read from at most its last `TAIL_BYTES`.
pub fn tail(path: &Path) -> Option<Vec<String>> {
    let mut f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(size.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut data = Vec::new();
    f.take(TAIL_BYTES).read_to_end(&mut data).ok()?;
    let text = String::from_utf8_lossy(&data);
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    Some(lines[lines.len().saturating_sub(TAIL_LINES)..].to_vec())
}

/// The output of a task: (lines, note). `named` is the path from the log; `archived` the
/// archive's copy (`<archive>/<session>/tasks/<file name>`).
pub fn output(named: Option<&Path>, archived: Option<PathBuf>) -> (Vec<String>, String) {
    let Some(named) = named else {
        return (Vec::new(), "no output file".into());
    };
    if let Some(lines) = tail(named) {
        let note = if lines.is_empty() {
            "(no output yet)"
        } else {
            ""
        };
        return (lines, note.into());
    }
    match archived.as_deref().and_then(tail) {
        Some(lines) => (lines, "(archived copy)".into()),
        None => (
            Vec::new(),
            "output no longer available (Claude Code deleted the file and it was not archived)"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_lines_the_archive_and_nothing() {
        let dir = std::env::temp_dir().join(format!("ccboard-taskout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bg1.output");
        let text: String = (1..=100).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&file, &text).unwrap();
        let (lines, note) = output(Some(&file), None);
        assert_eq!(
            (
                lines.len(),
                lines[0].as_str(),
                lines[39].as_str(),
                note.as_str()
            ),
            (40, "line 61", "line 100", "")
        );
        let copy = dir.join("copy.output");
        std::fs::write(&copy, "saved\n").unwrap();
        let gone = dir.join("gone.output");
        assert_eq!(
            output(Some(&gone), Some(copy)),
            (vec!["saved".to_string()], "(archived copy)".into())
        );
        assert!(
            output(Some(&gone), None)
                .1
                .starts_with("output no longer available")
        );
        assert_eq!(output(None, None).1, "no output file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
