//! Test runs found in Bash commands, and their summary read from the output (port of
//! the reference's `testruns.py`).

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

/// (framework, pattern on the command), in the order they are tried.
static RUNNERS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    vec![
        // not pytest.ini; the look-ahead of the reference is written as a word check below
        (
            "pytest",
            re(r"\bpytest\b([^.\w-]|$)|python[0-9.]* -m pytest"),
        ),
        ("unittest", re(r"python[0-9.]* -m unittest\b")),
        ("jest", re(r"\bjest\b")),
        ("vitest", re(r"\bvitest\b")),
        ("cargo", re(r"\bcargo (?:test|nextest)\b")),
        ("go", re(r"\bgo test\b")),
        ("npm", re(r"\b(?:npm|pnpm|yarn|bun) (?:run )?test\b")),
    ]
});

static PYTEST_SUMMARY: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^=*\s*((?:\d+ \w+(?:, )?)+) in ([\d.]+)s"));
static PYTEST_FAILED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^(?:FAILED|ERROR) (\S+)"));
static JEST: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^Tests:\s+(.*?)\s*$"));
static JEST_FAILED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*✕ (.+?)(?: \(\d+ ms\))?$"));
static VITEST: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*Tests\s+(.*?)\s*$"));
static VITEST_FAILED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*(?:×|✗|FAIL)\s+(\S.*?)$"));
static CARGO: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"test result: (\w+)\. (\d+) passed; (\d+) failed;(?: (\d+) ignored;)?(?:.*?finished in ([\d.]+)s)?",
    )
});
static CARGO_FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^---- (\S+) stdout ----"));
static GO_FAIL: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^--- FAIL: (\S+)"));
static GO_OK: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^ok\s"));
static GO_FAIL_PKG: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^FAIL\s+\S"));
static UNITTEST: LazyLock<Regex> =
    LazyLock::new(|| re(r"Ran (\d+) tests? in ([\d.]+)s\s+(OK|FAILED)(?: \((.*?)\))?"));
static UNITTEST_FAILED: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^(?:FAIL|ERROR): (\S+)"));
static COUNTS: LazyLock<Regex> = LazyLock::new(|| re(r"(\d+) (\w+)"));
static KEY_COUNTS: LazyLock<Regex> = LazyLock::new(|| re(r"(\w+)=(\d+)"));

/// The summary of one test run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TestRun {
    /// `pytest`, `cargo`, `jest`, ...
    pub framework: String,
    /// Tests passed.
    pub passed: u64,
    /// Tests failed.
    pub failed: u64,
    /// Tests skipped or ignored.
    pub skipped: u64,
    /// Errors outside tests.
    pub errors: u64,
    /// Seconds the runner reported.
    pub duration: Option<f64>,
    /// Names of failing tests.
    pub failing: Vec<String>,
    /// A summary line was found.
    pub parsed: bool,
}

impl TestRun {
    /// A summary was found and nothing failed.
    pub fn ok(&self) -> bool {
        self.parsed && self.failed == 0 && self.errors == 0
    }
}

/// The test framework a command runs, if any.
pub fn detect(command: &str) -> Option<&'static str> {
    let first = command.trim();
    RUNNERS
        .iter()
        .find(|(_, pat)| pat.is_match(first))
        .map(|(name, _)| *name)
}

/// "3 failed, 5 passed" → [("failed", 3), ("passed", 5)].
fn counts(text: &str) -> Vec<(String, u64)> {
    let pairs = COUNTS.captures_iter(text);
    pairs
        .map(|c| (c[2].to_string(), c[1].parse().unwrap_or(0)))
        .collect()
}

fn get(counts: &[(String, u64)], key: &str) -> u64 {
    counts
        .iter()
        .rev()
        .find(|(k, _)| k == key)
        .map_or(0, |(_, n)| *n)
}

/// Unique captures of group 1, in order.
fn names(pattern: &Regex, text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in pattern.captures_iter(text) {
        let name = c[1].to_string();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The run's numbers, read from the output of `framework`.
pub fn parse_output(framework: &str, output: &str) -> TestRun {
    let mut run = TestRun {
        framework: framework.to_string(),
        ..TestRun::default()
    };
    let parsed = match framework {
        "unittest" => unittest(&mut run, output) || pytest(&mut run, output),
        "pytest" => pytest(&mut run, output),
        "npm" => pytest(&mut run, output) || jest(&mut run, output) || vitest(&mut run, output),
        "jest" => jest(&mut run, output),
        "vitest" => vitest(&mut run, output),
        "cargo" => cargo(&mut run, output),
        "go" => go(&mut run, output),
        _ => false,
    };
    run.parsed = parsed;
    run
}

fn unittest(run: &mut TestRun, output: &str) -> bool {
    let Some(m) = UNITTEST.captures(output) else {
        return false;
    };
    let total: u64 = m[1].parse().unwrap_or(0);
    let detail = m.get(4).map_or("", |d| d.as_str());
    let pairs: Vec<(String, u64)> = KEY_COUNTS
        .captures_iter(detail)
        .map(|c| (c[1].to_string(), c[2].parse().unwrap_or(0)))
        .collect();
    run.failed = get(&pairs, "failures");
    run.errors = get(&pairs, "errors");
    run.passed = total.saturating_sub(run.failed + run.errors);
    run.duration = m[2].parse().ok();
    run.failing = names(&UNITTEST_FAILED, output);
    true
}

fn pytest(run: &mut TestRun, output: &str) -> bool {
    let Some(m) = PYTEST_SUMMARY.captures_iter(output).last() else {
        return false;
    };
    let c = counts(&m[1]);
    run.passed = get(&c, "passed");
    run.failed = get(&c, "failed");
    run.skipped = get(&c, "skipped");
    run.errors = get(&c, "errors") + get(&c, "error");
    run.duration = m[2].parse().ok();
    run.failing = names(&PYTEST_FAILED, output);
    true
}

fn jest(run: &mut TestRun, output: &str) -> bool {
    let Some(m) = JEST.captures(output) else {
        return false;
    };
    let c = counts(&m[1]);
    (run.passed, run.failed, run.skipped) =
        (get(&c, "passed"), get(&c, "failed"), get(&c, "skipped"));
    run.failing = names(&JEST_FAILED, output);
    true
}

fn vitest(run: &mut TestRun, output: &str) -> bool {
    let Some(m) = VITEST.captures(output) else {
        return false;
    };
    let c = counts(&m[1]);
    (run.passed, run.failed, run.skipped) =
        (get(&c, "passed"), get(&c, "failed"), get(&c, "skipped"));
    run.failing = names(&VITEST_FAILED, output).into_iter().take(20).collect();
    true
}

fn cargo(run: &mut TestRun, output: &str) -> bool {
    let mut found = false;
    for m in CARGO.captures_iter(output) {
        found = true;
        run.passed += m[2].parse::<u64>().unwrap_or(0);
        run.failed += m[3].parse::<u64>().unwrap_or(0);
        run.skipped += m.get(4).map_or(0, |n| n.as_str().parse().unwrap_or(0));
        if let Some(secs) = m.get(5).and_then(|d| d.as_str().parse::<f64>().ok()) {
            let total = run.duration.unwrap_or(0.0) + secs;
            run.duration = Some((total * 1000.0).round() / 1000.0);
        }
    }
    if found {
        run.failing = names(&CARGO_FAIL, output);
    }
    found
}

fn go(run: &mut TestRun, output: &str) -> bool {
    run.failing = names(&GO_FAIL, output);
    let oks = GO_OK.find_iter(output).count() as u64;
    let fails = GO_FAIL_PKG.find_iter(output).count() as u64;
    if oks == 0 && fails == 0 && run.failing.is_empty() {
        return false;
    }
    run.passed = oks;
    run.failed = fails.max(run.failing.len() as u64);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_runners() {
        assert_eq!(detect("uv run pytest -q tests/"), Some("pytest"));
        assert_eq!(detect("python3 -m pytest"), Some("pytest"));
        assert_eq!(detect("npx jest --ci"), Some("jest"));
        assert_eq!(detect("cargo test --release"), Some("cargo"));
        assert_eq!(detect("go test ./..."), Some("go"));
        assert_eq!(detect("npm test"), Some("npm"));
        assert_eq!(detect("ls -la"), None);
        assert_eq!(detect("pytest.ini"), None);
        assert_eq!(detect("cat pytest-cov.txt"), None);
    }

    #[test]
    fn parses_pytest() {
        let out = "FAILED tests/test_a.py::test_x - AssertionError\nFAILED tests/test_b.py::test_y\n==== 2 failed, 150 passed, 1 skipped in 51.21s ====";
        let r = parse_output("pytest", out);
        assert_eq!(
            (r.passed, r.failed, r.skipped, r.duration),
            (150, 2, 1, Some(51.21))
        );
        assert_eq!(
            r.failing,
            ["tests/test_a.py::test_x", "tests/test_b.py::test_y"]
        );
        assert!(!r.ok());
        assert!(parse_output("pytest", "5 passed in 0.5s").ok());
    }

    #[test]
    fn parses_others() {
        let r = parse_output(
            "jest",
            "  ✕ renders (12 ms)\nTests:       1 failed, 5 passed, 6 total\n",
        );
        assert_eq!(
            (r.passed, r.failed, r.failing.clone()),
            (5, 1, vec!["renders".to_string()])
        );
        let r = parse_output(
            "cargo",
            "---- tests::bad stdout ----\ntest result: FAILED. 9 passed; 1 failed; 2 ignored; finished in 0.31s\ntest result: ok. 3 passed; 0 failed; 0 ignored; finished in 0.02s",
        );
        assert_eq!((r.passed, r.failed, r.skipped), (12, 1, 2));
        assert_eq!(
            (r.failing.clone(), r.duration),
            (vec!["tests::bad".to_string()], Some(0.33))
        );
        let r = parse_output(
            "go",
            "--- FAIL: TestThing (0.00s)\nFAIL\nFAIL\tpkg/x\t0.5s\nok  \tpkg/y\t0.1s",
        );
        assert_eq!(
            (r.passed, r.failed, r.failing),
            (1, 1, vec!["TestThing".to_string()])
        );
        let r = parse_output(
            "unittest",
            "Ran 7 tests in 0.012s\n\nFAILED (failures=1, errors=1)",
        );
        assert_eq!((r.passed, r.failed, r.errors), (5, 1, 1));
        assert!(!parse_output("pytest", "no summary here").parsed);
    }
}
