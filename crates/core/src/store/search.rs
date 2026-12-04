//! Queries: full-text search, the sessions list, statistics, and the sessions that
//! touched a file (ports of the reference's `grep.py`, `sessions.py`, `stats.py`,
//! `history.py`).

use std::collections::BTreeMap;

use regex::{Regex, RegexBuilder};
use rusqlite::{Connection, params_from_iter, types::Value as Sql};
use serde::Serialize;

use crate::adapter::claude::time::parse_ms;
use crate::state::timing::WAIT_CAP_MS;

/// What can be searched, and the FTS table behind each.
pub const KINDS: [(&str, &str); 5] = [
    ("commands", "fts_commands"),
    ("files", "fts_paths"),
    ("prompts", "fts_prompts"),
    ("answers", "fts_answers"),
    ("notes", "fts_notes"),
];

const REGEX_CHARS: &str = ".^$*+?{}[]\\|()";

/// One search hit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    /// When the session started.
    pub started: Option<String>,
    /// The session.
    pub session_id: String,
    /// The session's folder.
    pub project: Option<String>,
    /// The turn.
    pub turn: i64,
    /// `commands`, `files`, `prompts`, `answers` or `notes`.
    pub kind: String,
    /// The matching line, on one line.
    pub line: String,
}

/// How to search.
#[derive(Debug, Clone)]
pub struct SearchOptions {
    /// Which kinds (default: all).
    pub kinds: Vec<String>,
    /// Only sessions in this folder or below.
    pub project: Option<String>,
    /// Only sessions updated in the last this many days.
    pub since_days: Option<f64>,
    /// Ignore case.
    pub ignore_case: bool,
    /// At most this many hits.
    pub limit: usize,
    /// "Now" in seconds since 1970 (tests).
    pub now: f64,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            kinds: KINDS.iter().map(|(k, _)| k.to_string()).collect(),
            project: None,
            since_days: None,
            ignore_case: false,
            limit: 50,
            now: crate::paths::now_secs(),
        }
    }
}

/// Plain words as an FTS5 phrase list (each word quoted, so punctuation is literal).
fn fts_query(pattern: &str) -> String {
    let words = Regex::new(r"\w+").unwrap();
    let quoted: Vec<String> = words
        .find_iter(pattern)
        .map(|w| format!("\"{}\"", w.as_str().replace('"', "\"\"")))
        .collect();
    quoted.join(" ")
}

/// An ISO 8601 UTC time `secs` seconds since 1970.
pub fn iso(secs: f64) -> String {
    let ms = (secs * 1000.0) as i64;
    let days = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let (h, min, s, milli) = (
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000,
    );
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{s:02}.{milli:03}Z")
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn session_filters(
    opts_project: Option<&str>,
    since_days: Option<f64>,
    now: f64,
    where_: &mut Vec<String>,
    args: &mut Vec<Sql>,
) {
    if let Some(project) = opts_project {
        // the folder or one below it, compared as text: LIKE took `_` and `%` in a folder
        // name as wildcards and ignored case (review STO-15)
        let under = format!("{}/", project.trim_end_matches('/'));
        where_.push("(s.project = ? OR substr(s.project, 1, ?) = ?)".into());
        args.push(Sql::Text(project.to_string()));
        args.push(Sql::Integer(under.chars().count() as i64));
        args.push(Sql::Text(under));
    }
    if let Some(days) = since_days {
        where_.push("s.last_update >= ?".into());
        args.push(Sql::Text(iso(now - days * 86_400.0)));
    }
}

/// Search every indexed session; newest sessions first.
pub fn search(
    conn: &Connection,
    pattern: &str,
    opts: &SearchOptions,
) -> rusqlite::Result<Vec<Hit>> {
    if pattern.trim().is_empty() {
        return newest(conn, opts);
    }
    // a pattern with regex characters is a regex when it is a valid one and stacks no
    // quantifier; otherwise ("C++", "a**", "a[b") it is the words typed, searched
    // literally. Rust's parser takes "C++" as (C+)+, a valid regex that matched every
    // "C" (review STO-1; an invalid regex found nothing and said nothing, 2026-12-02)
    let build = |source: &str| {
        RegexBuilder::new(source)
            .case_insensitive(opts.ignore_case)
            .build()
    };
    let stacked = Regex::new(r"[*+?]\s*[*+]").expect("a valid pattern");
    let as_regex = (pattern.chars().any(|c| REGEX_CHARS.contains(c)) && !stacked.is_match(pattern))
        .then(|| build(pattern).ok())
        .flatten();
    let (rx, words) = match as_regex {
        Some(rx) => (rx, String::new()),
        None => {
            let Ok(rx) = build(&regex::escape(pattern)) else {
                return Ok(Vec::new()); // an escaped pattern always builds
            };
            (rx, fts_query(pattern))
        }
    };
    // one query over the kinds asked for, ordered in SQL, read only until `limit` hits:
    // a regex has no FTS words, and loading every indexed text to sort it froze the
    // hub (review STO-5)
    let mut parts = Vec::new();
    let mut args: Vec<Sql> = Vec::new();
    for (order, (kind, table)) in KINDS.iter().enumerate() {
        if !opts.kinds.iter().any(|x| x == kind) {
            continue;
        }
        let mut where_ = Vec::new();
        if !words.is_empty() {
            where_.push("e.text MATCH ?".to_string());
            args.push(Sql::Text(words.clone()));
        }
        session_filters(
            opts.project.as_deref(),
            opts.since_days,
            opts.now,
            &mut where_,
            &mut args,
        );
        let filter = if where_.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_.join(" AND "))
        };
        parts.push(format!(
            "SELECT s.started AS started, e.session_id, s.project, e.turn, e.seq AS seq,
                    e.text, '{kind}', {order} AS k
             FROM {table} e LEFT JOIN sessions s ON s.id = e.session_id {filter}"
        ));
    }
    let mut hits = Vec::new();
    if parts.is_empty() {
        return Ok(hits);
    }
    let sql = format!(
        "{} ORDER BY started DESC, seq DESC, k",
        parts.join(" UNION ALL ")
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(args))?;
    while let Some(r) = rows.next()? {
        let text: String = r.get(5)?;
        let Some(line) = text.lines().find(|l| rx.is_match(l)) else {
            continue;
        };
        hits.push(Hit {
            started: r.get(0)?,
            session_id: r.get(1)?,
            project: r.get(2)?,
            turn: r.get(3)?,
            kind: r.get(6)?,
            line: line.split_whitespace().collect::<Vec<_>>().join(" "),
        });
        if hits.len() >= opts.limit {
            break;
        }
    }
    Ok(hits)
}

/// With no query: the newest entries of the kinds asked for, newest session first, then
/// the latest line (phase 9.3a, the prompt library). No FTS: a plain ORDER BY with LIMIT.
fn newest(conn: &Connection, opts: &SearchOptions) -> rusqlite::Result<Vec<Hit>> {
    let mut rows = Vec::new();
    for (kind, table) in KINDS
        .iter()
        .filter(|(k, _)| opts.kinds.iter().any(|x| x == k))
    {
        let mut where_ = Vec::new();
        let mut args: Vec<Sql> = Vec::new();
        session_filters(
            opts.project.as_deref(),
            opts.since_days,
            opts.now,
            &mut where_,
            &mut args,
        );
        let filter = if where_.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_.join(" AND "))
        };
        args.push(Sql::Integer(opts.limit as i64));
        let sql = format!(
            "SELECT s.started, e.session_id, s.project, e.turn, e.seq, e.text FROM {table} e
             LEFT JOIN sessions s ON s.id = e.session_id {filter}
             ORDER BY s.started DESC, e.seq DESC LIMIT ?"
        );
        let mut stmt = conn.prepare(&sql)?;
        let found = stmt.query_map(params_from_iter(args), |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                kind.to_string(),
            ))
        })?;
        rows.extend(found.collect::<Result<Vec<_>, _>>()?);
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then(b.4.cmp(&a.4)));
    rows.truncate(opts.limit);
    Ok(rows
        .into_iter()
        .map(|(started, session_id, project, turn, _, text, kind)| Hit {
            started,
            session_id,
            project,
            turn,
            kind,
            line: text
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        })
        .collect())
}

/// One row of the sessions list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionRow {
    /// The session id.
    pub id: String,
    /// When it started.
    pub started: Option<String>,
    /// Its last line's time.
    pub last_update: Option<String>,
    /// Its folder.
    pub project: Option<String>,
    /// Its title.
    pub title: Option<String>,
    /// Turns.
    pub turns: i64,
    /// Claude Code's saved total cost.
    pub cost: Option<f64>,
    /// Bytes of the archived log.
    pub size: i64,
}

/// Indexed sessions, newest first; `query` filters on title, project and id, `day` on the
/// local day (`YYYY-MM-DD` at that offset, as the day view counts them) they started. The
/// day is part of the query, so `limit` counts that day's sessions only (review PRO-8 =
/// STO-2); a day that is not a date lists none.
pub fn sessions(
    conn: &Connection,
    query: Option<&str>,
    day: Option<(&str, chrono::FixedOffset)>,
    limit: usize,
) -> rusqlite::Result<Vec<SessionRow>> {
    // the words as typed: `_` and `%` in them are letters, not LIKE's wildcards (review
    // STO-15; the folder filter of `search` had the same fix)
    let escaped = query
        .unwrap_or("")
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let like = format!("%{escaped}%");
    let (from, to) = match day {
        None => (None, None),
        Some((day, offset)) => match day_bounds(day, offset) {
            Some((from, to)) => (Some(from), Some(to)),
            None => return Ok(Vec::new()),
        },
    };
    let mut stmt = conn.prepare(
        "SELECT id, started, last_update, project, title, turns, cost, size FROM sessions
         WHERE (coalesce(title, '') LIKE ?1 ESCAPE '\\'
                OR coalesce(project, '') LIKE ?1 ESCAPE '\\'
                OR id LIKE ?1 ESCAPE '\\')
           AND (?3 IS NULL OR (started >= ?3 AND started < ?4))
         ORDER BY started DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(rusqlite::params![like, limit as i64, from, to], |r| {
        Ok(SessionRow {
            id: r.get(0)?,
            started: r.get(1)?,
            last_update: r.get(2)?,
            project: r.get(3)?,
            title: r.get(4)?,
            turns: r.get(5)?,
            cost: r.get(6)?,
            size: r.get(7)?,
        })
    })?;
    rows.collect()
}

/// A local day's start and end (the next day's start) in UTC, as the index writes times.
fn day_bounds(day: &str, offset: chrono::FixedOffset) -> Option<(String, String)> {
    let date = chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    let midnight = date.and_hms_opt(0, 0, 0)?.and_utc().timestamp();
    let start = midnight - i64::from(offset.local_minus_utc());
    Some((iso(start as f64), iso((start + 86_400) as f64)))
}

/// One day and project of statistics.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StatsRow {
    /// The day (UTC), `YYYY-MM-DD`.
    pub day: String,
    /// The folder.
    pub project: String,
    /// Sessions.
    pub sessions: u64,
    /// Turns.
    pub turns: u64,
    /// Cost in US dollars (Claude Code's saved totals).
    pub cost: f64,
    /// Seconds Claude worked (the sum of turn durations).
    pub working: f64,
    /// Seconds Claude waited for the user (gaps to the next prompt, each capped at 30 minutes).
    pub waiting: f64,
    /// Bash commands.
    pub commands: u64,
    /// Failed commands.
    pub failed: u64,
    /// Other tool calls.
    pub tools: u64,
    /// Edits.
    pub edits: u64,
    /// Turns that ran tests.
    pub test_turns: u64,
    /// Turns whose last test run passed.
    pub test_green: u64,
    /// The most changed files: (path, changes).
    pub top_files: Vec<(String, u64)>,
    /// Share of test turns that passed.
    pub pass_rate: Option<f64>,
}

type SessionKey = (String, Option<String>, Option<String>, Option<f64>);
type TurnRow = (
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<bool>,
    Option<i64>,
);

/// Statistics per day and project, newest first.
pub fn stats(
    conn: &Connection,
    days: Option<f64>,
    project: Option<&str>,
    now: f64,
) -> rusqlite::Result<Vec<StatsRow>> {
    let mut where_ = Vec::new();
    let mut args: Vec<Sql> = Vec::new();
    session_filters(project, days, now, &mut where_, &mut args);
    let filter = if where_.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", where_.join(" AND "))
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT s.id, s.project, s.started, s.cost FROM sessions s {filter}"
    ))?;
    let sessions: Vec<SessionKey> = stmt
        .query_map(params_from_iter(args), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut rows: BTreeMap<(String, String), StatsRow> = BTreeMap::new();
    let mut files: BTreeMap<(String, String), BTreeMap<String, u64>> = BTreeMap::new();
    for (id, proj, started, cost) in sessions {
        let key = (
            started
                .as_deref()
                .map_or("?".into(), |s| s.chars().take(10).collect()),
            proj.unwrap_or_else(|| "?".into()),
        );
        let r = rows.entry(key.clone()).or_insert_with(|| StatsRow {
            day: key.0.clone(),
            project: key.1.clone(),
            ..StatsRow::default()
        });
        r.sessions += 1;
        r.cost += cost.unwrap_or(0.0);
        let mut stmt = conn.prepare("SELECT started, duration_ms, commands, failed, edits, tests_ok, tools FROM turns WHERE session_id = ?1 ORDER BY turn")?;
        let turns: Vec<TurnRow> = stmt
            .query_map([&id], |t| {
                Ok((
                    t.get(0)?,
                    t.get(1)?,
                    t.get(2)?,
                    t.get(3)?,
                    t.get(4)?,
                    t.get(5)?,
                    t.get(6)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        add_turns(r, &turns);
        let mut stmt = conn.prepare(
            "SELECT path, count(*) FROM file_versions WHERE session_id = ?1 GROUP BY path",
        )?;
        let counts = files.entry(key).or_default();
        for row in stmt.query_map([&id], |f| Ok((f.get::<_, String>(0)?, f.get::<_, i64>(1)?)))? {
            let (path, n) = row?;
            *counts.entry(path).or_default() += n as u64;
        }
    }
    for (key, r) in rows.iter_mut() {
        let mut top: Vec<(String, u64)> =
            files.remove(key).unwrap_or_default().into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        r.top_files = top.into_iter().take(5).collect();
        r.pass_rate = (r.test_turns > 0).then(|| r.test_green as f64 / r.test_turns as f64);
    }
    Ok(rows.into_values().rev().collect())
}

fn add_turns(r: &mut StatsRow, turns: &[TurnRow]) {
    for (i, (start, dur, cmds, failed, edits, tests_ok, tools)) in turns.iter().enumerate() {
        r.turns += 1;
        r.working += dur.unwrap_or(0) as f64 / 1000.0;
        r.commands += cmds.unwrap_or(0) as u64;
        r.failed += failed.unwrap_or(0) as u64;
        r.edits += edits.unwrap_or(0) as u64;
        r.tools += tools.unwrap_or(0) as u64;
        if let Some(ok) = tests_ok {
            r.test_turns += 1;
            r.test_green += u64::from(*ok);
        }
        let next = turns
            .get(i + 1)
            .and_then(|t| t.0.as_deref())
            .and_then(parse_ms);
        if let (Some(a), Some(b)) = (start.as_deref().and_then(parse_ms), next) {
            let gap = (b - a - dur.unwrap_or(0)).max(0) as u64;
            r.waiting += gap.min(WAIT_CAP_MS) as f64 / 1000.0;
        }
    }
}

/// One local day of the day view (phase 9.3c).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DayRow {
    /// The local day, `YYYY-MM-DD`.
    pub day: String,
    /// Sessions that started that day.
    pub sessions: u64,
    /// Their turns.
    pub turns: u64,
    /// Their cost in US dollars (Claude Code's saved totals).
    pub cost_usd: f64,
    /// Seconds Claude worked.
    pub working_s: f64,
    /// Seconds Claude waited for the user.
    pub waiting_s: f64,
    /// Turns whose last test run passed.
    pub tests_passed: u64,
    /// Turns whose last test run failed.
    pub tests_failed: u64,
}

/// The local day (`YYYY-MM-DD`) of an ISO time at a fixed offset from UTC; the caller
/// gives the offset, so nothing here reads the machine's zone.
pub fn local_day(ts: &str, offset: chrono::FixedOffset) -> Option<String> {
    let at = chrono::DateTime::from_timestamp_millis(parse_ms(ts)?)?;
    Some(at.with_timezone(&offset).format("%Y-%m-%d").to_string())
}

/// The day view (phase 9.3c): per local day (at `offset`), the sessions that started that
/// day in the last `since` days, with their turns, cost, working and waiting time and test
/// turns. Oldest day first.
pub fn days(
    conn: &Connection,
    since: f64,
    now: f64,
    offset: chrono::FixedOffset,
) -> rusqlite::Result<Vec<DayRow>> {
    // the sessions that started in the window: a day is a session's start day, so one
    // that only went on inside the window is no row of it (review STO-13)
    let mut stmt =
        conn.prepare("SELECT s.id, s.started, s.cost FROM sessions s WHERE s.started >= ?1")?;
    let sessions: Vec<(String, Option<String>, Option<f64>)> = stmt
        .query_map([iso(now - since * 86_400.0)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut out: BTreeMap<String, DayRow> = BTreeMap::new();
    let mut turns_of = conn.prepare(
        "SELECT started, duration_ms, commands, failed, edits, tests_ok, tools FROM turns
         WHERE session_id = ?1 ORDER BY turn",
    )?;
    for (id, started, cost) in sessions {
        let Some(day) = started.as_deref().and_then(|s| local_day(s, offset)) else {
            continue;
        };
        let turns: Vec<TurnRow> = turns_of
            .query_map([&id], |t| {
                Ok((
                    t.get(0)?,
                    t.get(1)?,
                    t.get(2)?,
                    t.get(3)?,
                    t.get(4)?,
                    t.get(5)?,
                    t.get(6)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        let mut s = StatsRow::default();
        add_turns(&mut s, &turns);
        let row = out.entry(day.clone()).or_insert_with(|| DayRow {
            day,
            ..DayRow::default()
        });
        row.sessions += 1;
        row.turns += s.turns;
        row.cost_usd += cost.unwrap_or(0.0);
        row.working_s += s.working;
        row.waiting_s += s.waiting;
        row.tests_passed += s.test_green;
        row.tests_failed += s.test_turns - s.test_green;
    }
    Ok(out.into_values().collect())
}

/// One earlier change of a file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    /// The session.
    pub session_id: String,
    /// Its folder.
    pub project: Option<String>,
    /// When the session started.
    pub started: Option<String>,
    /// The turn.
    pub turn: i64,
    /// The log line of the change.
    pub seq: i64,
    /// The file.
    pub path: String,
    /// The call that changed it.
    pub call_id: String,
    /// Lines added.
    pub added: i64,
    /// Lines removed.
    pub removed: i64,
    /// The first line of the turn's prompt.
    pub prompt: String,
}

/// Changes of `path` (or of any file under `project`) in indexed sessions, newest first.
pub fn history(
    conn: &Connection,
    path: Option<&str>,
    project: Option<&str>,
    exclude: Option<&str>,
    limit: usize,
) -> rusqlite::Result<Vec<Change>> {
    // a folder is compared as text, never as a LIKE pattern (review STO-15)
    let (cond, arg) = match (path, project) {
        (Some(p), _) => ("v.path = ?1", crate::state::turns::normalize(p)),
        (None, Some(p)) => (
            "substr(v.path, 1, length(?1)) = ?1",
            format!("{}/", p.trim_end_matches('/')),
        ),
        _ => return Ok(Vec::new()),
    };
    let sql = format!(
        "SELECT v.session_id, s.project, s.started, v.turn, v.seq, v.path, v.call_id, v.added, v.removed, t.prompt
         FROM file_versions v JOIN sessions s ON s.id = v.session_id
         LEFT JOIN turns t ON t.session_id = v.session_id AND t.turn = v.turn
         WHERE {cond} AND v.session_id != ?2 ORDER BY s.started DESC, v.seq DESC LIMIT ?3"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        rusqlite::params![arg, exclude.unwrap_or(""), limit as i64],
        |r| {
            let prompt: Option<String> = r.get(9)?;
            Ok(Change {
                session_id: r.get(0)?,
                project: r.get(1)?,
                started: r.get(2)?,
                turn: r.get(3)?,
                seq: r.get(4)?,
                path: r.get(5)?,
                call_id: r.get(6)?,
                added: r.get(7)?,
                removed: r.get(8)?,
                prompt: prompt
                    .map(|p| crate::state::first_line(&p))
                    .unwrap_or_default(),
            })
        },
    )?;
    rows.collect()
}
