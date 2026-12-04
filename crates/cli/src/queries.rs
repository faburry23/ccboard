//! The commands that read the store: sessions, grep, stats, history, approvals, export,
//! clean, reindex.

use std::path::PathBuf;

use ccboard_core::export::redact::{Identity, Report};
use ccboard_core::export::{
    FORMATS, Options, Transcript, best_copy, default_name, render, render_redacted,
};
use ccboard_core::follow::Locator;
use ccboard_core::paths::{Dirs, now_secs};
use ccboard_core::store::archive::{archived, clean_archive};
use ccboard_core::store::db::Connection;
use ccboard_core::store::search::{
    SearchOptions, history as file_history, search, sessions as list_sessions, stats as day_stats,
};
use ccboard_core::store::{archive_dir, db, db_path, index, notes, settings};

use crate::Which;

/// The database, brought up to date with the archive first.
fn store() -> anyhow::Result<(Dirs, Connection)> {
    let dirs = Dirs::from_env();
    let conn = db::open(&db_path(&dirs.app))?;
    index::ensure(&conn, &archive_dir(&dirs.app))?;
    Ok((dirs, conn))
}

fn day(ts: Option<&str>) -> String {
    ccboard_core::export::utc(ts, true)
}

fn human_size(n: i64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if v < 1024.0 || unit == "GB" {
            return if unit == "B" {
                format!("{v:.0} {unit}")
            } else {
                format!("{v:.1} {unit}")
            };
        }
        v /= 1024.0;
    }
    unreachable!()
}

#[derive(clap::Args)]
pub struct SessionsArgs {
    /// Only sessions whose title, folder or id contains this.
    query: Option<String>,
    /// How many to show.
    #[arg(long, default_value_t = 30)]
    limit: usize,
}

pub fn sessions(a: &SessionsArgs) -> anyhow::Result<u8> {
    let (_, conn) = store()?;
    let rows = list_sessions(&conn, a.query.as_deref(), None, a.limit)?;
    let home = std::env::var("HOME").unwrap_or_default();
    for r in &rows {
        let project = r.project.clone().unwrap_or_else(|| "?".into());
        let project = if home.is_empty() {
            project
        } else {
            project.replacen(&home, "~", 1)
        };
        let id: String = r.id.chars().take(8).collect();
        println!(
            "{:16}  {:>4}  {:>9}  {id}  {project}  {}",
            day(r.started.as_deref()),
            r.turns,
            human_size(r.size),
            r.title.as_deref().unwrap_or("").trim()
        );
    }
    println!(
        "{} session{}",
        rows.len(),
        if rows.len() == 1 { "" } else { "s" }
    );
    Ok(u8::from(rows.is_empty()))
}

#[derive(clap::Args)]
pub struct GrepArgs {
    /// Words, or a regular expression.
    pattern: String,
    /// Only sessions of this folder (and below).
    #[arg(long, value_name = "DIR")]
    project: Option<String>,
    /// Where to look (repeatable): commands, files, prompts, answers, notes.
    #[arg(long = "in", value_name = "KIND")]
    kinds: Vec<String>,
    /// Only sessions active in the last DAYS days.
    #[arg(long, value_name = "DAYS")]
    since: Option<f64>,
    /// Ignore case.
    #[arg(short = 'i')]
    ignore_case: bool,
    /// Most rows shown.
    #[arg(long, default_value_t = 50)]
    limit: usize,
}

pub fn grep(a: &GrepArgs) -> anyhow::Result<u8> {
    let (_, conn) = store()?;
    let mut opts = SearchOptions {
        project: a.project.clone(),
        since_days: a.since,
        ignore_case: a.ignore_case,
        limit: a.limit,
        ..SearchOptions::default()
    };
    if !a.kinds.is_empty() {
        opts.kinds = a.kinds.clone();
    }
    let hits = search(&conn, &a.pattern, &opts)?;
    let label = |k: &str| {
        match k {
            "commands" => "$",
            "files" => "file",
            "prompts" => "you",
            "answers" => "claude",
            other => other,
        }
        .to_string()
    };
    for h in &hits {
        let id: String = h.session_id.chars().take(8).collect();
        let line: String = h.line.chars().take(160).collect();
        println!(
            "{}  {id}  {:>4}  {:<6}  {line}",
            day(h.started.as_deref()),
            h.turn,
            label(&h.kind)
        );
    }
    Ok(u8::from(hits.is_empty()))
}

#[derive(clap::Args)]
pub struct StatsArgs {
    /// Sessions active in the last N days.
    #[arg(long, default_value_t = 7.0)]
    days: f64,
    /// Every project (default: this folder's).
    #[arg(long)]
    all: bool,
    /// This project (and below).
    #[arg(long, value_name = "DIR")]
    project: Option<String>,
    /// `table` or `json`.
    #[arg(long, default_value = "table")]
    format: String,
}

pub fn stats(a: &StatsArgs) -> anyhow::Result<u8> {
    let (_, conn) = store()?;
    let here = std::env::current_dir()?.to_string_lossy().into_owned();
    let project = if a.all {
        None
    } else {
        Some(a.project.clone().unwrap_or(here))
    };
    let rows = day_stats(&conn, Some(a.days), project.as_deref(), now_secs())?;
    if a.format == "json" {
        println!("{}", serde_json::to_string_pretty(&rows)?);
        return Ok(u8::from(rows.is_empty()));
    }
    println!(
        "{:<10}  {:<30}  {:>8}  {:>5}  {:>8}  {:>8}  {:>8}  {:>9}  tests",
        "day", "project", "sessions", "turns", "cost", "claude", "you", "$ (✗)"
    );
    for r in &rows {
        let tests = if r.test_turns > 0 {
            format!("{}/{}", r.test_green, r.test_turns)
        } else {
            "–".into()
        };
        let dur = |s: f64| ccboard_core::export::fmt_duration((s * 1000.0) as u64);
        println!(
            "{:<10}  {:<30}  {:>8}  {:>5}  {:>8}  {:>8}  {:>8}  {:>9}  {tests}",
            r.day,
            r.project,
            r.sessions,
            r.turns,
            format!("${:.2}", r.cost),
            dur(r.working),
            dur(r.waiting),
            format!("{} ({})", r.commands, r.failed)
        );
    }
    Ok(u8::from(rows.is_empty()))
}

#[derive(clap::Args)]
pub struct HistoryArgs {
    /// The file.
    path: PathBuf,
    /// Most rows shown.
    #[arg(long, default_value_t = 100)]
    limit: usize,
}

pub fn history(a: &HistoryArgs) -> anyhow::Result<u8> {
    let (_, conn) = store()?;
    // the index keeps paths with `/` (paths::slash)
    let path = ccboard_core::paths::canonical(&a.path).unwrap_or_else(|_| a.path.clone());
    let path = ccboard_core::paths::slash(&path.to_string_lossy());
    let found = file_history(&conn, Some(&path), None, None, a.limit)?;
    for c in &found {
        let id: String = c.session_id.chars().take(8).collect();
        let prompt: String = c.prompt.chars().take(80).collect();
        println!(
            "{}  {id}  turn {:<4} +{} −{}  {prompt}",
            day(c.started.as_deref()),
            c.turn,
            c.added,
            c.removed
        );
    }
    Ok(u8::from(found.is_empty()))
}

#[derive(clap::Args)]
pub struct ApprovalsArgs {
    /// The last N days.
    #[arg(long, default_value_t = 7.0)]
    days: f64,
}

pub fn approvals(a: &ApprovalsArgs) -> anyhow::Result<u8> {
    let (_, conn) = store()?;
    let sugs = settings::suggest(&conn, Some(a.days), now_secs())?;
    println!(
        "Commands you approved by hand in the last {} days, most often first:\n",
        a.days
    );
    for s in &sugs {
        let example: String = s
            .example
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(70)
            .collect();
        println!("{:>4}×  {example:<70}  {}", s.count, s.rule);
    }
    println!("\nTo stop being asked, add the rules you trust to Claude Code's settings.json:\n");
    let rules: Vec<String> = sugs
        .iter()
        .map(|s| format!("      \"{}\"", s.rule))
        .collect();
    println!(
        "  \"permissions\": {{\n    \"allow\": [\n{}\n    ]\n  }}\n",
        rules.join(",\n")
    );
    println!("Only sessions ccboard was watching are counted.");
    Ok(u8::from(sugs.is_empty()))
}

/// A count of at least 1 (`--lines 0` panicked the export, review STO-3).
fn at_least_one(text: &str) -> Result<usize, String> {
    match text.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err("a whole number of at least 1".into()),
    }
}

#[derive(clap::Args)]
pub struct ExportArgs {
    /// A session id, id prefix or log path (default: this folder's session).
    session: Option<String>,
    /// md, html, json or review.
    #[arg(long, default_value = "md")]
    format: String,
    /// The output file, or - for stdout (default: a new file here).
    #[arg(short, long, value_name = "FILE")]
    output: Option<String>,
    /// One stream only: commands, diffs or conversation.
    #[arg(long)]
    only: Option<String>,
    /// Do not cut long outputs and diffs.
    #[arg(long)]
    full: bool,
    /// Lines kept of a long output (at least 1).
    #[arg(long, default_value_t = 40, value_parser = at_least_one)]
    lines: usize,
    /// Include thinking that has text.
    #[arg(long)]
    include_thinking: bool,
    /// Replace secrets and anonymize; writes a report next to the export.
    #[arg(long)]
    redact: bool,
    /// With no SESSION: this folder's session instead of the current folder's.
    #[arg(long, value_name = "DIR")]
    project: Option<PathBuf>,
}

/// The log to export: a path, an id or prefix (archive first), or the folder's session.
fn find_log(
    dirs: &Dirs,
    session: Option<&str>,
    project: Option<PathBuf>,
) -> anyhow::Result<PathBuf> {
    let archive = archive_dir(&dirs.app);
    if let Some(s) = session {
        let path = PathBuf::from(s);
        if path.exists() {
            return Ok(path);
        }
        let hits: Vec<_> = archived(&archive)
            .into_iter()
            .filter(|a| a.session_id.starts_with(s))
            .collect();
        if let [one] = &hits[..] {
            return Ok(archive.join(format!("{}.jsonl", one.session_id)));
        }
        let which = Which {
            session: Some(s.to_string()),
            ..Which::default()
        };
        let found = Locator::new(dirs.clone(), crate::status::target(&which)?)
            .poll()
            .filter(|f| f.path.exists());
        return found
            .map(|f| f.path)
            .ok_or_else(|| anyhow::anyhow!("no session matches {s:?} (see ccboard sessions)"));
    }
    let which = Which {
        project,
        ..Which::default()
    };
    let found = Locator::new(dirs.clone(), crate::status::target(&which)?).poll();
    let found = found.ok_or_else(|| {
        anyhow::anyhow!("no session found for this folder; pass a SESSION (see ccboard sessions)")
    })?;
    let archived = archive.join(format!("{}.jsonl", found.session_id));
    best_copy(&archived, Some(&found.path))
        .ok_or_else(|| anyhow::anyhow!("the session's log is gone"))
}

pub fn export(a: &ExportArgs) -> anyhow::Result<u8> {
    anyhow::ensure!(
        FORMATS.contains(&a.format.as_str()),
        "unknown format {:?} (md, html, json, review)",
        a.format
    );
    let (dirs, conn) = store()?;
    let path = find_log(&dirs, a.session.as_deref(), a.project.clone())?;
    let mut t = Transcript::load(&path)?;
    let id = t.meta.session_id.clone().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    t.notes = notes::notes_get(&conn, &id)?;
    t.marks = notes::marks(&conn, &id)?;
    let options = Options {
        only: a.only.clone(),
        full: a.full,
        lines: a.lines,
        thinking: a.include_thinking,
        turn: None,
        home: std::env::var("HOME").ok(),
    };
    let mut report = Report::default();
    let text = if a.redact {
        let who = Identity::of_this_machine();
        render_redacted(&t, &a.format, &options, &who, &mut report)
    } else {
        render(&t, &a.format, &options)
    }
    .unwrap_or_default();
    let out = a
        .output
        .clone()
        .unwrap_or_else(|| default_name(&id, &a.format));
    if out == "-" {
        print!("{text}");
        return Ok(0);
    }
    std::fs::write(&out, &text)?;
    println!("wrote {out}");
    if a.redact {
        let rep = format!("{out}.redact.txt");
        std::fs::write(&rep, report.summary())?;
        println!(
            "{rep}  ({} replacement(s); review the export before sharing)",
            report.hits.len()
        );
    }
    Ok(0)
}

#[derive(clap::Args)]
pub struct CleanArgs {
    /// Only list what would be removed.
    #[arg(long)]
    dry_run: bool,
    /// Also remove archived sessions not updated for N days.
    #[arg(long, value_name = "N")]
    archive_days: Option<f64>,
    /// Also remove the oldest archived sessions until the archive is under M MB.
    #[arg(long, value_name = "M")]
    archive_max_mb: Option<f64>,
}

pub fn clean(a: &CleanArgs) -> anyhow::Result<u8> {
    let dirs = Dirs::from_env();
    let archive = archive_dir(&dirs.app);
    let verb = if a.dry_run { "would remove" } else { "removed" };
    let mut locks = 0;
    // as ccview: never the lock of a session Claude is still running (review STO-14)
    let running: std::collections::HashSet<String> =
        ccboard_core::follow::status::live_sessions(&dirs.claude)
            .into_iter()
            .map(|l| l.id)
            .collect();
    for s in archived(&archive)
        .into_iter()
        .filter(|s| !s.held && !running.contains(&s.session_id))
    {
        let lock = archive.join(format!("{}.lock", s.session_id));
        if !lock.exists() {
            continue;
        }
        if a.dry_run || ccboard_core::store::archive::remove_free_lock(&archive, &s.session_id) {
            locks += 1;
        }
    }
    println!("{verb} {locks} stale lock file(s)");
    if a.archive_days.is_none() && a.archive_max_mb.is_none() {
        return Ok(0);
    }
    let conn = db::open(&db_path(&dirs.app))?;
    let gone = clean_archive(
        &archive,
        Some(&conn),
        a.archive_days,
        a.archive_max_mb,
        a.dry_run,
        now_secs(),
    );
    for s in &gone {
        println!("{verb}  {}  {}", s.session_id, human_size(s.size as i64));
    }
    let freed: u64 = gone.iter().map(|s| s.size).sum();
    println!(
        "{verb} {} archived sessions ({}); notes and bookmarks kept",
        gone.len(),
        human_size(freed as i64)
    );
    Ok(0)
}

pub fn reindex() -> anyhow::Result<u8> {
    let dirs = Dirs::from_env();
    let conn = db::open(&db_path(&dirs.app))?;
    let n = index::reindex(&conn, &archive_dir(&dirs.app))?;
    println!("indexed {n} archived sessions");
    Ok(0)
}

#[derive(clap::Args)]
pub struct QueryArgs {
    /// A read-only SQL statement (see docs/SCHEMA.md).
    sql: String,
    /// At most this many rows (50 by default, 1000 at most).
    #[arg(long)]
    limit: Option<usize>,
    /// Print JSON instead of a table.
    #[arg(long)]
    json: bool,
    /// Values for the statement's `?` placeholders, comma-separated.
    #[arg(long, value_delimiter = ',')]
    params: Vec<String>,
}

pub fn query(a: &QueryArgs) -> anyhow::Result<u8> {
    let dirs = Dirs::from_env();
    let path = db_path(&dirs.app);
    anyhow::ensure!(path.exists(), "no database yet at {}", path.display());
    let mut conn = ccboard_core::store::query::open_readonly(&path)?;
    let rows = ccboard_core::store::query::query_readonly(&mut conn, &a.sql, &a.params, a.limit)?;
    if a.json {
        let objects: Vec<serde_json::Value> = rows
            .rows
            .iter()
            .map(|r| {
                serde_json::Value::Object(
                    rows.columns
                        .iter()
                        .cloned()
                        .zip(r.iter().cloned())
                        .collect(),
                )
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&objects)?);
        return Ok(0);
    }
    let cell = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => s.split_whitespace().collect::<Vec<_>>().join(" "),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    };
    let table: Vec<Vec<String>> = rows
        .rows
        .iter()
        .map(|r| {
            r.iter()
                .map(|v| cell(v).chars().take(80).collect())
                .collect()
        })
        .collect();
    let widths: Vec<usize> = (0..rows.columns.len())
        .map(|i| {
            table
                .iter()
                .map(|r| r[i].chars().count())
                .chain([rows.columns[i].len()])
                .max()
                .unwrap_or(0)
        })
        .collect();
    let line = |cells: &[String]| {
        cells
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:<w$}"))
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_string()
    };
    println!("{}", line(&rows.columns));
    for r in &table {
        println!("{}", line(r));
    }
    println!(
        "({} row{})",
        table.len(),
        if table.len() == 1 { "" } else { "s" }
    );
    Ok(0)
}
