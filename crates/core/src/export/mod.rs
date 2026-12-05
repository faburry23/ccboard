//! Exports of a session: Markdown, HTML, JSON and review (PLAN 7.6). Redaction is on by
//! default for anything that leaves the machine.

pub mod html;
pub mod json;
pub mod markdown;
pub mod redact;
pub mod review;
pub mod transcript;

use std::path::{Path, PathBuf};

pub use transcript::Transcript;

use crate::adapter::claude::time::parse_ms;
use crate::store::search::iso;

/// The export formats.
pub const FORMATS: [&str; 4] = ["md", "html", "json", "review"];

/// How to export.
#[derive(Debug, Clone)]
pub struct Options {
    /// One stream only: `commands`, `diffs` or `conversation`.
    pub only: Option<String>,
    /// Whole outputs and diffs, not their head and tail.
    pub full: bool,
    /// Lines kept of a long output or diff.
    pub lines: usize,
    /// Include Claude's visible thinking.
    pub thinking: bool,
    /// Only this turn: its prompt, commands, diffs and answer (phase 9.3d).
    pub turn: Option<u32>,
    /// The home folder shown as `~` in the review's paths outside the project; the
    /// caller passes it, rendering reads no environment (review STO-16).
    pub home: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            only: None,
            full: false,
            lines: 40,
            thinking: false,
            turn: None,
            home: None,
        }
    }
}

/// An export of `t` in `format`, or `None` for an unknown format.
pub fn render(t: &Transcript, format: &str, o: &Options) -> Option<String> {
    if let Some(turn) = o.turn {
        let one = t.only_turn(turn);
        let o = Options {
            turn: None,
            ..o.clone()
        };
        return render(&one, format, &o);
    }
    Some(match format {
        "md" => markdown::render(t, o),
        "html" => html::render(t, o),
        "json" => json::render(t, o),
        "review" => review::render(t, o),
        _ => return None,
    })
}

/// An export with secrets redacted, as everything that leaves the machine is made: the
/// transcript's strings (prompts, commands, inputs, outputs, notes) first, so a secret
/// is caught where its rule can see it, then the rendered text, which also anonymizes
/// (review STO-4: a rendered diff, quote, HTML tag or JSON string hid
/// `NAME=value` from the line-start rule).
pub fn render_redacted(
    t: &Transcript,
    format: &str,
    o: &Options,
    who: &redact::Identity,
    report: &mut redact::Report,
) -> Option<String> {
    let mut clean = secrets_out(t, report);
    if format == "review" {
        // the review's files before their first change come from the raw log, not from
        // the events cleaned above (review STO-18)
        let originals = crate::state::versions::first_originals_from_log(&t.path)
            .into_iter()
            .map(|(id, text)| {
                let text = text.map(|s| redact::redact_in_log(&s, report).unwrap_or(s));
                (id, text)
            })
            .collect();
        clean.originals = Some(originals);
    }
    let text = render(&clean, format, o)?;
    Some(redact::redact(&text, who, report))
}

/// The transcript with every event's strings, the notes and the bookmark labels
/// redacted.
fn secrets_out(t: &Transcript, report: &mut redact::Report) -> Transcript {
    let events = t
        .events
        .iter()
        .map(|e| {
            let Ok(mut v) = serde_json::to_value(e) else {
                return e.clone();
            };
            redact::redact_value(&mut v, report);
            serde_json::from_value(v).unwrap_or_else(|_| e.clone())
        })
        .collect();
    let mut clean = Transcript::build(&t.path, t.meta.clone(), events);
    clean.notes = redact::redact_secrets(&t.notes, report);
    clean.marks = t
        .marks
        .iter()
        .map(|m| crate::store::notes::Mark {
            label: redact::redact_secrets(&m.label, report),
            ..m.clone()
        })
        .collect();
    clean
}

/// The copy of a session to export: the archive, unless the original has more (the
/// archive is a prefix of it).
pub fn best_copy(archive: &Path, original: Option<&Path>) -> Option<PathBuf> {
    let copies = [Some(archive), original]
        .into_iter()
        .flatten()
        .filter(|p| p.exists());
    copies
        .max_by_key(|p| (std::fs::metadata(p).map_or(0, |m| m.len()), *p == archive))
        .map(Path::to_path_buf)
}

/// The file name of an export: one turn's is `<short id>-turn-<n>.<ext>` (phase 9.3d).
pub fn export_name(session_id: &str, format: &str, turn: Option<u32>) -> String {
    let Some(turn) = turn else {
        return default_name(session_id, format);
    };
    let ext = if format == "review" {
        "review.md"
    } else {
        format
    };
    let short: String = session_id.chars().take(8).collect();
    format!("{short}-turn-{turn}.{ext}")
}

/// The file name an export gets by default.
pub fn default_name(session_id: &str, format: &str) -> String {
    let ext = if format == "review" {
        "review.md"
    } else {
        format
    };
    let now = iso(crate::paths::now_secs());
    let stamp = format!(
        "{}{}{}-{}{}",
        &now[0..4],
        &now[5..7],
        &now[8..10],
        &now[11..13],
        &now[14..16]
    );
    let short: String = session_id.chars().take(8).collect();
    format!("ccboard-{stamp}-{short}.{ext}")
}

/// Notices an export shows (the compaction summary and turn timings are left out).
pub fn shown_notice(kind: &str) -> bool {
    kind != "compact_summary" && kind != "turn_duration"
}

/// A log timestamp as UTC text: `YYYY-MM-DD HH:MM` (or `HH:MM`), `?` when unreadable.
pub fn utc(ts: Option<&str>, with_date: bool) -> String {
    let Some(ms) = ts.and_then(parse_ms) else {
        return "?".into();
    };
    let text = iso(ms as f64 / 1000.0);
    if with_date {
        format!("{} {}", &text[..10], &text[11..16])
    } else {
        text[11..16].to_string()
    }
}

/// Now as `YYYY-MM-DD HH:MM` UTC.
pub fn now_utc() -> String {
    let text = iso(crate::paths::now_secs());
    format!("{} {}", &text[..10], &text[11..16])
}

/// Now as ISO 8601 UTC.
pub fn now_iso() -> String {
    iso(crate::paths::now_secs())
}

/// A duration as the reference wrote it: `850ms`, `1.5s`, `2m05s`.
pub fn fmt_duration(ms: u64) -> String {
    let s = ms as f64 / 1000.0;
    if s < 1.0 {
        format!("{ms}ms")
    } else if s < 60.0 {
        format!("{s:.1}s")
    } else {
        format!("{}m{:02}s", ms / 60_000, ms / 1000 % 60)
    }
}
