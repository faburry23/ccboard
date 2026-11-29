//! The user's own risk rules (step 6.1): `<app dir>/rules.toml`, read when a follower
//! starts and again whenever the file changes. A rule matches a regex on the raw command
//! (`pattern`), or a program with arguments (`command` + `flags`, every flag present):
//!
//! ```toml
//! [[rule]]
//! name = "terraform-destroy"
//! level = "danger"            # danger (default) or caution
//! pattern = 'terraform\s+(destroy|apply\s+-auto-approve)'
//! reason = "changes real infrastructure"
//!
//! [[rule]]
//! name = "npm-publish"
//! command = "npm"
//! flags = ["publish"]
//! ```
//!
//! A file that cannot be read or understood gives no rules and one message, which the
//! errors pane and the CLI show; it never stops anything.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

use regex::Regex;
use serde::Deserialize;

use super::risk::Simple;
use crate::model::FindingLevel;

/// The file's name in the app folder.
pub const FILE: &str = "rules.toml";

/// What a user rule matches.
#[derive(Debug, Clone)]
pub enum Matcher {
    /// A regex on the raw command line.
    Pattern(Regex),
    /// A program (its name, without the path) with all these arguments.
    Command {
        /// The program.
        command: String,
        /// Arguments that must all be present.
        flags: Vec<String>,
    },
}

/// One rule from the file.
#[derive(Debug, Clone)]
pub struct UserRule {
    /// Its name (shown in the finding's detail).
    pub name: String,
    /// Danger or caution.
    pub level: FindingLevel,
    /// Why, in words.
    pub reason: String,
    /// What it matches.
    pub matcher: Matcher,
}

impl UserRule {
    /// Whether the rule matches this command line (`simple`: its simple commands).
    pub fn matches(&self, raw: &str, simple: &[Simple]) -> bool {
        match &self.matcher {
            Matcher::Pattern(rx) => rx.is_match(raw),
            Matcher::Command { command, flags } => simple.iter().any(|c| {
                c.cmd() == command && flags.iter().all(|f| c.args().iter().any(|a| a == f))
            }),
        }
    }
}

/// The rules of one file, or what is wrong with it.
#[derive(Debug, Clone, Default)]
pub struct UserRules {
    /// The rules (none when the file is missing or wrong).
    pub rules: Vec<UserRule>,
    /// "rules.toml: line 3 ...", when the file could not be used.
    pub error: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    rule: Vec<RawRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    name: String,
    #[serde(default)]
    level: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    pattern: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    flags: Vec<String>,
}

/// The rules in a file's text.
pub fn parse(text: &str) -> UserRules {
    let fail = |msg: String| UserRules {
        rules: Vec::new(),
        error: Some(format!("{FILE}: {msg}")),
    };
    let file: File = match toml::from_str(text) {
        Ok(f) => f,
        Err(e) => return fail(e.to_string().trim().replace('\n', " ")),
    };
    let mut rules = Vec::new();
    for r in file.rule {
        let level = match r.level.as_deref().unwrap_or("danger") {
            "danger" => FindingLevel::Danger,
            "caution" => FindingLevel::Caution,
            other => {
                return fail(format!(
                    "rule {:?}: level {other:?} is not danger or caution",
                    r.name
                ));
            }
        };
        let matcher = match (r.pattern, r.command) {
            (Some(p), None) if r.flags.is_empty() => match Regex::new(&p) {
                Ok(rx) => Matcher::Pattern(rx),
                Err(e) => return fail(format!("rule {:?}: bad pattern: {e}", r.name)),
            },
            (None, Some(command)) if !command.trim().is_empty() => Matcher::Command {
                command: command.trim().to_string(),
                flags: r.flags,
            },
            _ => {
                return fail(format!(
                    "rule {:?}: needs either `pattern`, or `command` with optional `flags`",
                    r.name
                ));
            }
        };
        let reason = r
            .reason
            .unwrap_or_else(|| format!("matches your rule {}", r.name));
        rules.push(UserRule {
            name: r.name,
            level,
            reason,
            matcher,
        });
    }
    UserRules { rules, error: None }
}

/// The rules in a file; a missing file is no rules and no error.
pub fn load(path: &Path) -> UserRules {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => UserRules::default(),
        Err(e) => UserRules {
            rules: Vec::new(),
            error: Some(format!("{FILE}: cannot be read: {e}")),
        },
    }
}

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Every follower shares one copy of a file's rules, read again when the file changes.
type Cached = (PathBuf, Stamp, Arc<UserRules>);

static CACHE: LazyLock<Mutex<Vec<Cached>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// The rules in `path` now (a stat per call; the file is read only when it changed).
pub fn current(path: &Path) -> Arc<UserRules> {
    let now = stamp(path);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = cache.iter_mut().find(|(p, _, _)| p == path) {
        if entry.1 != now {
            entry.1 = now;
            entry.2 = Arc::new(load(path));
        }
        return entry.2.clone();
    }
    let rules = Arc::new(load(path));
    cache.push((path.to_path_buf(), now, rules.clone()));
    rules
}
