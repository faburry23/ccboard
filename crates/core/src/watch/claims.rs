//! Unverified claims (port of the reference's `watch/claims.py`): the final answer says
//! the tests pass, lint is clean or it builds, and nothing in the turn backs that up. A
//! phrase heuristic, and it says so.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::model::{Event, EventBody, Finding, FindingKind, FindingLevel};
use crate::state::testruns::{detect, parse_output};

fn re(p: &str) -> Regex {
    Regex::new(p).expect("a valid pattern")
}

/// What a final answer can claim, and the phrases that claim it.
static PHRASES: LazyLock<Vec<(&'static str, Vec<Regex>)>> = LazyLock::new(|| {
    vec![
        (
            "tests",
            vec![
                re(r"(?i)\ball (?:of )?(?:the )?(?:\d+ )?tests (?:now )?pass"),
                re(r"(?i)\b\d+ (?:tests? )?passed\b"),
                re(r"(?i)\btests? (?:are |is )?(?:now )?(?:all )?(?:green|passing)\b"),
                re(r"(?i)\b(?:test )?suite (?:is )?(?:now )?(?:green|passes|passing)\b"),
                re(r"(?i)\btests pass\b"),
            ],
        ),
        (
            "lint",
            vec![
                re(r"(?i)\blint(?:ing|er)? (?:is |are )?(?:now )?clean\b"),
                re(r"(?i)\b(?:ruff|eslint|flake8)\b[^.\n]{0,30}\b(?:pass(?:es|ed)?|clean)\b"),
                re(r"(?i)\bno lint (?:errors|warnings|issues)\b"),
            ],
        ),
        (
            "build",
            vec![
                re(r"(?i)\bbuilds? (?:cleanly|successfully|fine|without errors)\b"),
                re(r"(?i)\b(?:it |the code |everything )compiles\b"),
                re(r"(?i)\bbuild (?:is )?(?:green|succeeds|succeeded|passes)\b"),
            ],
        ),
        (
            "typecheck",
            vec![
                re(
                    r"(?i)\b(?:mypy|pyright|tsc)\b[^.\n]{0,30}\b(?:pass(?:es|ed)?|clean|no errors)\b",
                ),
                re(r"(?i)\btype ?check(?:s|ing)? (?:is )?(?:clean|passes|passing)\b"),
            ],
        ),
    ]
});

const NEGATIONS: [&str; 20] = [
    "not", "don't", "doesn't", "didn't", "isn't", "aren't", "won't", "can't", "cannot", "never",
    "no", "fail", "fails", "failed", "failing", "if", "until", "once", "unless", "before",
];

static EVIDENCE: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    vec![
        (
            "lint",
            re(r"\b(?:ruff|eslint|flake8|golangci-lint|pylint|make[^|;&\n]*\blint)\b"),
        ),
        (
            "build",
            re(
                r"\b(?:make|cargo build|npm run build|pnpm build|yarn build|go build|tsc|uv build)\b",
            ),
        ),
        ("typecheck", re(r"\b(?:mypy|pyright|tsc)\b")),
        ("tests", re(r"\bmake[^|;&\n]*\btest\b")), // besides testruns::detect
    ]
});
static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[\w']+"));
const CHANGERS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

fn label(kind: &str) -> &str {
    match kind {
        "tests" => "tests pass",
        "lint" => "lint is clean",
        "build" => "it builds",
        _ => "types check",
    }
}

/// The last `n` characters before byte offset `end`.
fn before(text: &str, end: usize, n: usize) -> &str {
    let head = &text[..end];
    let start = head.char_indices().rev().nth(n - 1).map_or(0, |(i, _)| i);
    &head[start..]
}

/// What a final answer claims, among tests, lint, build, typecheck.
pub fn claims(text: &str) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for (kind, patterns) in PHRASES.iter() {
        let claimed = patterns.iter().any(|p| {
            p.find_iter(text).any(|m| {
                let lower = before(text, m.start(), 60).to_lowercase();
                let words: Vec<&str> = WORD.find_iter(&lower).map(|w| w.as_str()).collect();
                let last = &words[words.len().saturating_sub(6)..];
                !last.iter().any(|w| NEGATIONS.contains(w))
            })
        });
        if claimed {
            found.insert(*kind);
        }
    }
    found
}

#[derive(Debug, Clone)]
struct Evidence {
    ok: bool,
    detail: String,
}

/// Collects each turn's evidence and checks the final answer's claims against it.
#[derive(Debug, Default)]
pub struct ClaimsWatch {
    turn: u32,
    evidence: BTreeMap<u32, HashMap<&'static str, Vec<Evidence>>>,
    changed: BTreeMap<u32, bool>,
    pending: HashMap<String, (u32, Vec<&'static str>, Option<&'static str>)>,
    reported: HashSet<(u32, &'static str)>,
}

impl ClaimsWatch {
    fn kinds(command: &str) -> (Vec<&'static str>, Option<&'static str>) {
        let framework = detect(command);
        let mut kinds: Vec<&'static str> = EVIDENCE
            .iter()
            .filter(|(_, rx)| rx.is_match(command))
            .map(|(k, _)| *k)
            .collect();
        if framework.is_some() && !kinds.contains(&"tests") {
            kinds.push("tests");
        }
        (kinds, framework)
    }

    fn record(&mut self, r: &crate::model::ToolResult) {
        let Some((turn, kinds, framework)) = self.pending.remove(&r.tool_use_id) else {
            return;
        };
        let passed =
            !r.is_error && (matches!(r.exit_code, None | Some(0)) || r.benign_nonzero.is_some());
        for kind in kinds {
            let (mut ok, mut detail) = (passed, String::new());
            if let (true, Some(fw)) = (kind == "tests", framework) {
                let run = parse_output(fw, &r.content);
                if run.parsed {
                    ok = run.ok();
                    detail = if ok {
                        format!("{} passed", run.passed)
                    } else {
                        format!("{} failed", run.failed + run.errors)
                    };
                }
            }
            if !ok && detail.is_empty() {
                detail = r.exit_code.map_or("error".into(), |c| format!("exit {c}"));
            }
            self.evidence
                .entry(turn)
                .or_default()
                .entry(kind)
                .or_default()
                .push(Evidence { ok, detail });
        }
    }

    /// None when backed; else (verdict, detail).
    fn verdict(&self, turn: u32, kind: &str) -> Option<(&'static str, String)> {
        if let Some(last) = self
            .evidence
            .get(&turn)
            .and_then(|e| e.get(kind))
            .and_then(|r| r.last())
        {
            return (!last.ok).then(|| ("last run failed", last.detail.clone()));
        }
        let prev = turn
            .checked_sub(1)
            .and_then(|t| self.evidence.get(&t))
            .and_then(|e| e.get(kind))
            .and_then(|r| r.last());
        if prev.is_some_and(|p| p.ok) && !self.changed.get(&turn).copied().unwrap_or(false) {
            return None; // nothing changed since a passing run in the previous turn
        }
        Some(("no run", String::new()))
    }

    fn answer(&mut self, e: &Event, text: &str) -> Vec<Event> {
        let mut out = Vec::new();
        for kind in claims(text) {
            if self.reported.contains(&(e.turn, kind)) {
                continue;
            }
            let Some((verdict, detail)) = self.verdict(e.turn, kind) else {
                continue;
            };
            self.reported.insert((e.turn, kind));
            let what = if verdict == "no run" {
                format!("no {kind} run this turn")
            } else {
                format!("last run failed: {detail}")
            };
            let finding = Finding {
                kind: FindingKind::Claim,
                level: FindingLevel::Info,
                text: format!("claims {} · {what}", label(kind)),
                detail: format!(
                    "{kind}: {verdict} (a phrase heuristic: it read the answer, not your intent)"
                ),
                call_id: e.uuid.clone(),
            };
            out.push(Event {
                body: EventBody::Finding(finding),
                sidechain: false,
                ..e.clone()
            });
        }
        out
    }

    /// Findings for the unverified claims among `events`.
    pub fn feed(&mut self, events: &[Event]) -> Vec<Event> {
        let mut out = Vec::new();
        for e in events {
            match &e.body {
                EventBody::UserPrompt(_) => self.turn = e.turn,
                EventBody::ToolCall(c) if !e.sidechain => {
                    if CHANGERS.contains(&c.name.as_str()) {
                        self.changed.insert(e.turn, true);
                    } else if c.name == "Bash" {
                        let (kinds, fw) = Self::kinds(
                            c.input
                                .get("command")
                                .and_then(|v| v.as_str())
                                .unwrap_or(""),
                        );
                        if !kinds.is_empty() {
                            self.pending.insert(c.id.clone(), (e.turn, kinds, fw));
                        }
                    }
                }
                EventBody::ToolResult(r) => self.record(r),
                EventBody::AssistantText(t) if t.r#final && !e.sidechain && !t.is_error => {
                    out.extend(self.answer(e, &t.text));
                }
                _ => {}
            }
        }
        let keep = self.turn.saturating_sub(3); // a few turns, not the whole session
        self.evidence.retain(|t, _| *t >= keep);
        self.changed.retain(|t, _| *t >= keep);
        // a call whose result never came (killed, a cut log) was kept for good; its
        // evidence would go with its turn anyway (review FOL-20)
        self.pending.retain(|_, (t, _, _)| *t >= keep);
        self.reported.retain(|(t, _)| *t >= keep);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::Adapter;
    use crate::adapter::claude::ClaudeAdapter;

    #[test]
    fn a_test_run_that_never_ends_is_forgotten_with_its_turn() {
        // review FOL-20: `pending` let a call go only when its result came
        let mut adapter = ClaudeAdapter::new();
        let mut watch = ClaimsWatch::default();
        let mut feed = |v: serde_json::Value| {
            let events = adapter.feed(format!("{v}\n").as_bytes());
            watch.feed(&events);
        };
        let prompt = |n: u32| serde_json::json!({"type": "user", "message": {"content": format!("turn {n}")}});
        let run = |id: &str| {
            serde_json::json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": id, "name": "Bash", "input": {"command": "cargo test"}}]}})
        };
        feed(prompt(1));
        feed(run("killed"));
        for n in 2..=6 {
            feed(prompt(n));
        }
        feed(run("running"));
        let waiting: Vec<&str> = watch.pending.keys().map(String::as_str).collect();
        assert_eq!(waiting, ["running"]);
    }
}
