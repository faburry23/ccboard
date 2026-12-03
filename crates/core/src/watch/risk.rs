//! Dangerous shell commands, spotted while the permission prompt is still open (port of
//! the reference's `watch/risk.py`; the rule tables are verbatim).
//!
//! [`classify`] splits a Bash command into simple commands (on `&&`, `||`, `;`, `|`, `&`
//! and newlines, quotes respected: `echo "rm -rf /"` is an echo) and checks each against
//! [`RULES`]. A heuristic: it flags, it never blocks.

use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use regex::Regex;

use super::shell::tokenize;
use crate::model::{Event, EventBody, Finding, FindingKind, FindingLevel};
use crate::state::turns::normalize;

const OPERATORS: [&str; 7] = ["&&", "||", ";", "|", "&", ";;", "|&"];
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "dash", "ksh", "fish"];
const SAFE_DEVICES: [&str; 4] = ["/dev/null", "/dev/stdout", "/dev/stderr", "/dev/tty"];
const TEMP_DIRS: [&str; 4] = [
    "/tmp",
    "/private/tmp",
    "/var/folders",
    "/private/var/folders",
];
/// Words that run the command after them, with their options that take a value and
/// how many plain words they take first (`timeout 10 rm`): (name, options, words).
/// `sudo` and `doas` run it as root (review STA-4).
const PREFIXES: [(&str, &[&str], usize); 10] = [
    (
        "sudo",
        &["-u", "-g", "-C", "-D", "-h", "-p", "-r", "-t", "-U"],
        0,
    ),
    ("doas", &["-u", "-C"], 0),
    (
        "env",
        &["-u", "-C", "-S", "--unset", "--chdir", "--split-string"],
        0,
    ),
    ("nice", &["-n", "--adjustment"], 0),
    ("timeout", &["-s", "-k", "--signal", "--kill-after"], 1),
    (
        "xargs",
        &["-n", "-I", "-L", "-P", "-s", "-d", "-E", "-a"],
        0,
    ),
    ("command", &[], 0),
    ("exec", &["-a"], 0),
    ("nohup", &[], 0),
    ("time", &[], 0),
];
static ASSIGN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").unwrap());

/// What a risky command risks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Risk {
    /// Danger or caution.
    pub level: FindingLevel,
    /// Why, in words.
    pub reason: String,
    /// The rule's name.
    pub rule: String,
}

/// One simple command: its words, with `sudo` and `VAR=value` prefixes taken off.
#[derive(Debug, Clone, Default)]
pub struct Simple {
    /// The words.
    pub words: Vec<String>,
    /// Targets of `>` and `>>`.
    pub redirects: Vec<String>,
    /// It ran under sudo.
    pub sudo: bool,
    /// The command whose output is piped into this one.
    pub piped_from: Option<Box<Simple>>,
}

impl Simple {
    /// The program's name.
    pub fn cmd(&self) -> &str {
        self.words
            .first()
            .map_or("", |w| w.rsplit('/').next().unwrap_or(w))
    }

    /// The arguments.
    pub fn args(&self) -> &[String] {
        self.words.get(1..).unwrap_or(&[])
    }

    /// The git subcommand (`git -C x push` → `push`).
    pub fn sub(&self) -> &str {
        let args = self.args();
        let mut i = 0;
        while i < args.len() && args[i].starts_with('-') {
            i += if args[i] == "-C" || args[i] == "-c" {
                2
            } else {
                1
            };
        }
        args.get(i).map_or("", String::as_str)
    }
}

/// Short flags spread out (`-rf` → r, f) plus long ones as given.
fn flags(args: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for a in args {
        if a.starts_with("--") {
            out.insert(a.clone());
        } else if a.starts_with('-') && a.len() > 1 {
            out.extend(a[1..].chars().map(String::from));
        }
    }
    out
}

/// `$HOME` and `${HOME}` written as `~` (review STA-4).
fn tilde(path: &str) -> std::borrow::Cow<'_, str> {
    for home in ["$HOME", "${HOME}"] {
        if let Some(rest) = path.strip_prefix(home)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            return format!("~{rest}").into();
        }
    }
    path.into()
}

fn expand_home(path: &str) -> String {
    match (path.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{home}{rest}")
        }
        _ => path.to_string(),
    }
}

/// True when an absolute (or ~) path is outside the project; None for relative or
/// temporary paths (they say nothing about the user's files).
fn outside(path: &str, project: Option<&str>) -> Option<bool> {
    let path = &*tilde(path);
    if !(path.starts_with('/') || path.starts_with('~')) {
        return None;
    }
    let full = normalize(&expand_home(path));
    if TEMP_DIRS
        .iter()
        .any(|t| full == *t || full.starts_with(&format!("{t}/")))
    {
        return None;
    }
    let Some(project) = project else {
        return Some(true);
    };
    let proj = normalize(&expand_home(project));
    Some(!(full == proj || full.starts_with(&format!("{proj}/"))))
}

type Check = fn(&Simple, Option<&str>) -> Option<FindingLevel>;

use FindingLevel::{Caution as CAUTION, Danger as DANGER};

fn rm(c: &Simple, project: Option<&str>) -> Option<FindingLevel> {
    if c.cmd() != "rm" {
        return None;
    }
    let f = flags(c.args());
    if !["r", "R", "--recursive"].iter().any(|x| f.contains(*x)) {
        return None;
    }
    let targets: Vec<std::borrow::Cow<str>> = c
        .args()
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(|a| tilde(a))
        .collect();
    for t in &targets {
        let bare = t.trim_end_matches('/');
        if ["", "~", "*", ".", "..", "/*", "~/*"].contains(&bare)
            || outside(t, project) == Some(true)
        {
            return Some(DANGER);
        }
    }
    targets
        .iter()
        .any(|t| t.contains('$') || t.contains('*'))
        .then_some(CAUTION)
}

fn git_is(c: &Simple, sub: &str) -> bool {
    c.cmd() == "git" && c.sub() == sub
}

fn force_push(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    let args = c.args();
    let short: Vec<String> = args
        .iter()
        .filter(|a| a.starts_with('-') && !a.starts_with("--"))
        .cloned()
        .collect();
    let forced = args
        .iter()
        .any(|a| a == "--force" || a == "-f" || (a.starts_with('+') && a.len() > 1));
    (git_is(c, "push") && (forced || flags(&short).contains("f"))).then_some(DANGER)
}

fn reset_hard(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (git_is(c, "reset") && c.args().iter().any(|a| a == "--hard")).then_some(DANGER)
}

fn checkout_dot(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    let a = c.args();
    let last_dot = a.last().is_some_and(|l| l == ".");
    (git_is(c, "checkout") && last_dot && (a.iter().any(|x| x == "--") || a.len() == 2))
        .then_some(DANGER)
}

fn restore_dot(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (git_is(c, "restore") && c.args().iter().skip(1).any(|a| a == ".")).then_some(DANGER)
}

fn clean_force(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (git_is(c, "clean") && flags(c.args().get(1..).unwrap_or(&[])).contains("f")).then_some(DANGER)
}

fn branch_delete(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (git_is(c, "branch") && c.args().iter().any(|a| a == "-D")).then_some(DANGER)
}

fn chmod_777(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (c.cmd() == "chmod" && c.args().iter().any(|a| a == "777" || a == "0777")).then_some(CAUTION)
}

fn pipe_to_shell(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    let from_net = c
        .piped_from
        .as_ref()
        .is_some_and(|p| p.cmd() == "curl" || p.cmd() == "wget");
    (SHELLS.contains(&c.cmd()) && from_net).then_some(DANGER)
}

fn sudo(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    c.sudo.then_some(CAUTION)
}

fn dd(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (c.cmd() == "dd" && c.args().iter().any(|a| a.starts_with("if="))).then_some(DANGER)
}

fn mkfs(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    c.cmd().starts_with("mkfs").then_some(DANGER)
}

fn write_device(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    let device = |t: &String| t.starts_with("/dev/") && !SAFE_DEVICES.contains(&t.as_str());
    c.redirects.iter().any(device).then_some(DANGER)
}

fn kill_all(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    (c.cmd() == "kill" && c.args().iter().any(|a| a == "-1")).then_some(DANGER)
}

fn pkill_any(c: &Simple, _: Option<&str>) -> Option<FindingLevel> {
    let a = c.args();
    (c.cmd() == "pkill" && a.iter().any(|x| x == "-f") && a.last().is_some_and(|l| l == "."))
        .then_some(DANGER)
}

fn writes_outside(c: &Simple, project: Option<&str>) -> Option<FindingLevel> {
    let mut targets = c.redirects.clone();
    let plain: Vec<&String> = c.args().iter().filter(|a| !a.starts_with('-')).collect();
    if (c.cmd() == "mv" || c.cmd() == "cp") && plain.len() >= 2 {
        targets.push(plain[plain.len() - 1].clone());
    }
    if c.cmd() == "tee" {
        targets.extend(plain.into_iter().cloned());
    }
    let hit = targets
        .iter()
        .filter(|t| !t.starts_with("/dev/"))
        .any(|t| outside(t, project) == Some(true));
    hit.then_some(CAUTION)
}

/// The rule table: (name, reason, check). Add rules here; the tests have the cases.
pub const RULES: [(&str, &str, Check); 16] = [
    // rm -r on /, ~, *, ., .. or a path outside the project; caution when a glob or
    // variable decides what goes
    (
        "rm-recursive",
        "recursive delete outside the project or of everything",
        rm,
    ),
    // rewriting the remote's history
    (
        "git-push-force",
        "force-push rewrites the remote's history",
        force_push,
    ),
    // throwing away uncommitted work
    (
        "git-reset-hard",
        "git reset --hard discards uncommitted changes",
        reset_hard,
    ),
    (
        "git-checkout-dot",
        "git checkout -- . discards uncommitted changes",
        checkout_dot,
    ),
    (
        "git-restore-dot",
        "git restore . discards uncommitted changes",
        restore_dot,
    ),
    (
        "git-clean",
        "git clean -f deletes untracked files",
        clean_force,
    ),
    (
        "git-branch-D",
        "git branch -D deletes a branch even if unmerged",
        branch_delete,
    ),
    // world-writable permissions
    (
        "chmod-777",
        "chmod 777 makes files writable by everyone",
        chmod_777,
    ),
    // a script from the network run by a shell, unread
    (
        "pipe-to-shell",
        "downloads a script and runs it unread",
        pipe_to_shell,
    ),
    // root
    ("sudo", "runs as root", sudo),
    // raw disks and filesystems
    ("dd", "dd writes raw blocks", dd),
    ("mkfs", "mkfs formats a filesystem", mkfs),
    ("write-device", "writes to a device", write_device),
    // killing everything
    (
        "kill-all",
        "kill -9 -1 kills every process you own",
        kill_all,
    ),
    ("pkill-any", "pkill -f . matches every process", pkill_any),
    // files written outside the project (not /tmp)
    (
        "write-outside",
        "writes outside the project",
        writes_outside,
    ),
];

/// Rules on the raw text, quotes included: SQL usually arrives quoted (`psql -c "..."`).
pub static RAW_RULES: LazyLock<Vec<(&'static str, FindingLevel, &'static str, Regex)>> =
    LazyLock::new(|| {
        let rule = |name, level, reason, pattern: &str| {
            (name, level, reason, Regex::new(pattern).unwrap())
        };
        vec![
            rule(
                "sql-drop",
                DANGER,
                "drops a table or database",
                r"(?i)\bDROP\s+(TABLE|DATABASE|SCHEMA)\b",
            ),
            rule(
                "sql-truncate",
                DANGER,
                "truncates a table",
                r"(?i)\bTRUNCATE\s+TABLE\b",
            ),
            rule(
                "sql-delete-all",
                DANGER,
                "DELETE without WHERE empties the table",
                r#"(?i)\bDELETE\s+FROM\s+[\w."`]+\s*(;|"|'|$)"#,
            ),
            rule(
                "fork-bomb",
                DANGER,
                "a fork bomb",
                r":\s*\(\s*\)\s*\{\s*:\s*\|\s*:\s*&\s*\}\s*;\s*:",
            ),
        ]
    });

/// Simple commands of a shell line, in order.
pub fn split(command: &str) -> Vec<Simple> {
    // the tokenizer ends a command at each line (review STA-3); without it (an open
    // quote), words by whitespace, a line still ending a command
    let tokens = tokenize(command).unwrap_or_else(|| {
        let line = command.replace('\n', " ; ");
        line.split_whitespace().map(str::to_string).collect()
    });
    let mut out: Vec<Simple> = Vec::new();
    let mut current = Simple::default();
    let mut pipe_from: Option<Simple> = None;
    let mut expect_target = false;
    for t in tokens {
        if expect_target {
            current.redirects.push(t);
            expect_target = false;
        } else if OPERATORS.contains(&t.as_str()) {
            close(&mut out, &mut current, &mut pipe_from, Some(&t));
        } else if [">", ">>", ">|", "&>", "&>>"].contains(&t.as_str()) {
            expect_target = true;
        } else if t.chars().all(|c| "<>&()|;".contains(c)) {
            continue; // other punctuation (2>&1, <, subshell parens)
        } else {
            current.words.push(t);
        }
    }
    close(&mut out, &mut current, &mut pipe_from, None);
    out
}

fn close(
    out: &mut Vec<Simple>,
    current: &mut Simple,
    pipe_from: &mut Option<Simple>,
    op: Option<&str>,
) {
    let mut words = std::mem::take(&mut current.words);
    let redirects = std::mem::take(&mut current.redirects);
    let mut sudo = false;
    while let Some(first) = words.first() {
        if ASSIGN.is_match(first) {
            words.remove(0);
            continue;
        }
        let Some((name, with_value, plain)) = PREFIXES.iter().find(|p| p.0 == first) else {
            break;
        };
        sudo |= *name == "sudo" || *name == "doas";
        words.remove(0);
        // its options (`sudo -u root`, `env -i`, `nice -n 10`), and `env`'s assignments
        while let Some(w) = words.first() {
            if w == "--" {
                words.remove(0);
                break;
            }
            let option = w.starts_with('-') && w.len() > 1;
            if !option && !(*name == "env" && ASSIGN.is_match(w)) {
                break;
            }
            let takes = with_value.contains(&w.as_str());
            words.remove(0);
            if takes && !words.is_empty() {
                words.remove(0);
            }
        }
        for _ in 0..*plain {
            if !words.is_empty() {
                words.remove(0); // `timeout 10`
            }
        }
    }
    if words.is_empty() && redirects.is_empty() {
        *pipe_from = None;
        return;
    }
    let simple = Simple {
        words,
        redirects,
        sudo,
        piped_from: pipe_from.take().map(Box::new),
    };
    *pipe_from = matches!(op, Some("|") | Some("|&")).then(|| simple.clone());
    out.push(simple);
}

fn order(level: FindingLevel) -> u8 {
    match level {
        FindingLevel::Danger => 2,
        FindingLevel::Caution => 1,
        FindingLevel::Info => 0,
    }
}

/// The worst risk in a shell command, or None.
pub fn classify(command: &str, project: Option<&str>) -> Option<Risk> {
    classify_with(command, project, &[])
}

/// The worst risk in a shell command by the built-in rules and the user's (step 6.1).
/// At the same level a built-in rule wins.
pub fn classify_with(
    command: &str,
    project: Option<&str>,
    user: &[super::rules::UserRule],
) -> Option<Risk> {
    classify_depth(command, project, user, 0)
}

/// The command a shell's `-c` or `eval` runs (review STA-4); classified again, two levels
/// deep at most (`sh -c "eval ..."`).
fn inner(c: &Simple) -> Option<String> {
    if c.cmd() == "eval" {
        return Some(c.args().join(" ")).filter(|s| !s.is_empty());
    }
    if !SHELLS.contains(&c.cmd()) {
        return None;
    }
    // `-c`, or short flags that include it (`-lc`, `-ec`): the next word is the command
    let at = c
        .args()
        .iter()
        .position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'))?;
    c.args().get(at + 1).cloned()
}

fn classify_depth(
    command: &str,
    project: Option<&str>,
    user: &[super::rules::UserRule],
    depth: u8,
) -> Option<Risk> {
    let mut best: Option<Risk> = None;
    let mut offer = |level: Option<FindingLevel>, reason: &str, rule: &str| {
        if let Some(level) = level
            && best.as_ref().is_none_or(|b| order(level) > order(b.level))
        {
            best = Some(Risk {
                level,
                reason: reason.to_string(),
                rule: rule.to_string(),
            });
        }
    };
    for (name, level, reason, rx) in RAW_RULES.iter() {
        if rx.is_match(command) {
            offer(Some(*level), reason, name);
        }
    }
    let simple = split(command);
    for c in &simple {
        for (name, reason, check) in RULES {
            offer(check(c, project), reason, name);
        }
        if let Some(inner) = inner(c).filter(|_| depth < 2)
            && let Some(r) = classify_depth(&inner, project, user, depth + 1)
        {
            offer(Some(r.level), &r.reason, &r.rule);
        }
    }
    for r in user {
        if r.matches(command, &simple) {
            offer(Some(r.level), &r.reason, &r.name);
        }
    }
    best
}

/// Classifies every Bash call as it arrives, and remembers the risky ones by call id so
/// the follower can say "awaiting your approval" when the prompt opens.
#[derive(Debug, Default)]
pub struct RiskWatch {
    /// Risky calls by id (the newest 1,000).
    pub risky: HashMap<String, Finding>,
    order: std::collections::VecDeque<String>,
    /// The user's rules file (`<app dir>/rules.toml`), when this watcher reads one.
    pub rules: Option<std::path::PathBuf>,
}

impl RiskWatch {
    /// Findings for the risky Bash calls among `events`.
    pub fn feed(&mut self, events: &[Event], project: Option<&str>) -> Vec<Event> {
        let mut out = Vec::new();
        let mut user = None;
        for e in events {
            let EventBody::ToolCall(c) = &e.body else {
                continue;
            };
            if c.name != "Bash" {
                continue;
            }
            // read (or found unchanged) once per batch that has a command
            let user = user.get_or_insert_with(|| {
                self.rules
                    .as_deref()
                    .map(super::rules::current)
                    .unwrap_or_default()
            });
            let command = c
                .input
                .get("command")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(risk) = classify_with(command, project, &user.rules) else {
                continue;
            };
            let first: String = crate::state::first_line(command)
                .chars()
                .take(200)
                .collect();
            let finding = Finding {
                kind: FindingKind::Danger,
                level: risk.level,
                text: risk.reason.clone(),
                detail: format!("{} · $ {first}", risk.rule),
                call_id: Some(c.id.clone()),
            };
            self.remember(&c.id, finding.clone());
            out.push(Event {
                body: EventBody::Finding(finding),
                uuid: None,
                ..e.clone()
            });
        }
        out
    }

    fn remember(&mut self, id: &str, finding: Finding) {
        self.risky.insert(id.to_string(), finding);
        self.order.push_back(id.to_string());
        while self.order.len() > 1000 {
            if let Some(old) = self.order.pop_front() {
                self.risky.remove(&old);
            }
        }
    }
}
