//! Exports, compared with expected files under `tests/expected/` and with the
//! reference's own output for the same fixtures (`tests/expected/reference/`).
//!
//! `CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test export` rewrites the
//! expected files from the current code.

mod common;

use std::path::PathBuf;

use ccboard_core::export::redact::{Identity, Report, redact};
use ccboard_core::export::{FORMATS, Options, Transcript, render, render_redacted};
use common::fixtures;

const FIXTURES: [&str; 5] = ["mixed", "tasks", "todowrite", "claims", "usermod"];

fn expected_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/expected")
}

/// A fixture's transcript, loaded from a copy named like the reference's run
/// (`<name>.jsonl`), so the session file name matches.
fn transcript(name: &str) -> Transcript {
    Transcript::load(&fixtures().join(format!("{name}.jsonl"))).unwrap()
}

/// Lines that hold the export time or a log path, which differ on every run.
fn stable(text: &str) -> String {
    let lines = text.lines().filter(|l| {
        !l.contains("Exported by ") && !l.contains("\"exported_at\"") && !l.contains("\"log\"")
    });
    let out: Vec<String> = lines
        .map(|l| l.split(" · exported by ").next().unwrap_or(l).to_string())
        .collect();
    out.join("\n")
}

#[test]
fn outputs_match_the_expected_files() {
    let update = std::env::var_os("CCBOARD_UPDATE_EXPECTED").is_some();
    for name in FIXTURES {
        let t = transcript(name);
        for format in ["md", "html", "json", "review"] {
            let got = stable(&render(&t, format, &Options::default()).unwrap());
            let path = expected_dir().join(format!("{name}.{format}"));
            if update {
                std::fs::write(&path, &got).unwrap();
                continue;
            }
            let want = std::fs::read_to_string(&path)
                .unwrap_or_else(|_| panic!("missing {}", path.display()));
            assert_eq!(got, want, "{name}.{format}");
        }
    }
}

/// What differs from the reference's output on purpose (docs/EXPORT.md): the product
/// name, and the reference's syntax colouring in HTML.
fn like_reference(text: &str) -> String {
    stable(text).replace("from ccview", "from ccboard")
}

#[test]
fn markdown_and_review_match_the_reference() {
    for name in FIXTURES {
        let t = transcript(name);
        for format in ["md", "review"] {
            let ours = stable(&render(&t, format, &Options::default()).unwrap());
            let path = expected_dir()
                .join("reference")
                .join(format!("{name}.{format}"));
            let theirs = like_reference(&std::fs::read_to_string(&path).unwrap());
            let trim = |s: &str| {
                s.lines()
                    .map(str::trim_end)
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_string()
            };
            assert_eq!(
                trim(&ours),
                trim(&theirs),
                "{name}.{format} differs from the reference"
            );
        }
    }
}

#[test]
fn markdown_has_prompts_answers_commands_and_diffs() {
    let t = render(&transcript("mixed"), "md", &Options::default()).unwrap();
    assert!(t.contains("> Fix the greeting and run the tests"));
    assert!(t.contains("**Claude:**\n\nDone: greeting fixed, tests pass."));
    assert!(t.contains("```bash\npython -m pytest -q\n```") && t.contains("1 passed in 0.01s"));
    assert!(
        t.contains("**✎ edit** `/Users/dev/demo/hello.py`")
            && t.contains("-print('helo')\n+print('hello')")
    );
    assert!(t.contains("**$ changed by the command** `/Users/dev/demo/hello.py`"));
    assert!(
        t.contains("**✗ failed (exit 2)**")
            && t.contains("**⊘ denied**")
            && t.contains("~ No matches found")
    );
    assert!(t.contains("Contains command output verbatim"));
}

#[test]
fn html_answers_keep_no_script_links() {
    // review 2026-12-02: raw HTML is shown as text, but a Markdown link to `javascript:`
    // survived into the export as a working link
    use ccboard_core::export::html::markdown;
    let out = markdown(
        "[run](javascript:alert(1)) and [docs](https://example.com/a?b=1) and [top](#top) \
         and [mail](mailto:a@b.c) and [odd](JavaScript:void(0))",
    );
    assert!(!out.to_ascii_lowercase().contains("javascript:"), "{out}");
    assert!(out.contains(r#"href="https://example.com/a?b=1""#), "{out}");
    assert!(out.contains(r##"href="#top""##), "{out}");
    assert!(out.contains(r#"href="mailto:a@b.c""#), "{out}");
    assert_eq!(out.matches(r##"href="#">"##).count(), 2, "{out}");
}

#[test]
fn only_streams_and_thinking() {
    let md = |only: Option<&str>, thinking| {
        let o = Options {
            only: only.map(str::to_string),
            thinking,
            ..Options::default()
        };
        render(&transcript("mixed"), "md", &o).unwrap()
    };
    let (cmds, diffs, conv) = (
        md(Some("commands"), false),
        md(Some("diffs"), false),
        md(Some("conversation"), false),
    );
    assert!(
        cmds.contains("pytest") && !cmds.contains("Fix the greeting") && !cmds.contains("```diff")
    );
    assert!(diffs.contains("```diff") && !diffs.contains("pytest"));
    assert!(conv.contains("Fix the greeting") && !conv.contains("```bash"));
    assert!(!md(None, false).contains("Need to look at hello.py first."));
    assert!(md(None, true).contains("Need to look at hello.py first."));
}

#[test]
fn cut_and_fence() {
    use ccboard_core::export::markdown::{cut, fence};
    let text: String = (0..100)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let short = cut(&text, Some(10));
    assert!(
        short.contains("line 0") && short.contains("line 99") && short.contains("90 lines omitted")
    );
    assert_eq!(cut(&text, None), text);
    let f = fence("```\nnot the end\n```", "");
    assert!(f.starts_with("````") && f.ends_with("````"));
}

#[test]
fn todo_list_at_the_end() {
    let t = render(&transcript("tasks"), "md", &Options::default()).unwrap();
    assert!(t.trim_end().ends_with("- [x] Run 'echo three'"));
}

#[test]
fn html_escapes_everything_from_the_log() {
    let mut t = transcript("mixed");
    t.notes = "Look: <script>alert(1)</script> *ok*\n\n<div onclick=x>block</div>".into();
    let html = render(&t, "html", &Options::default()).unwrap();
    assert!(!html.contains("<script>alert"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;") && html.contains("<em>ok</em>"));
    assert!(!html.contains("<div onclick") && html.contains("&lt;div onclick=x&gt;"));
}

#[test]
fn json_carries_diffs_not_tool_data() {
    let doc: serde_json::Value =
        serde_json::from_str(&render(&transcript("mixed"), "json", &Options::default()).unwrap())
            .unwrap();
    assert_eq!(doc["format"], "ccboard-events/1");
    let edit = doc["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["tool_use_id"] == "toolu_edit1")
        .unwrap();
    assert!(edit.get("data").is_none());
    assert_eq!(edit["diffs"][0]["kind"], "edit");
}

#[test]
fn redaction_replaces_secrets_and_anonymizes() {
    let gh = format!("ghp_{}", "Fake".repeat(9));
    let text = format!(
        "token {gh}\nAPI_KEY=supersecretvalue\nsee /Users/maxwell/proj and maxwell@example.com on host bigbox\nby maxwell\n"
    );
    let who = Identity {
        home: "/Users/maxwell".into(),
        user: "maxwell".into(),
        host: "bigbox".into(),
    };
    let mut report = Report::default();
    let out = redact(&text, &who, &mut report);
    assert!(!out.contains(&gh) && out.contains("[REDACTED:github-token]"));
    assert!(out.contains("API_KEY=[REDACTED:secret-assignment]"));
    assert!(
        out.contains("~/proj")
            && out.contains("[email]")
            && out.contains("[host]")
            && out.contains("by [user]")
    );
    assert_eq!(report.hits.len(), 2);
    assert!(
        !report.summary().contains(&gh),
        "the report never repeats a secret"
    );
    let short = Identity {
        home: "/home/dev".into(),
        user: "dev".into(),
        host: String::new(),
    };
    let out = redact(
        "/home/dev/x and dev@x.io and the dev team",
        &short,
        &mut Report::default(),
    );
    assert_eq!(
        out, "~/x and [email] and the dev team",
        "short names only where clearly a user name"
    );
}

#[test]
fn one_turn_only() {
    // phase 9.3d: every format keeps only the turn asked for; the file is named for it
    use ccboard_core::export::export_name;
    let t = transcript("mixed");
    let prompt = |n: u32| {
        t.turns
            .iter()
            .find(|x| x.number == n)
            .and_then(|x| x.prompt.as_ref())
            .map(|(_, p)| p.text.lines().next().unwrap_or("").to_string())
            .unwrap()
    };
    let (first, second) = (prompt(1), prompt(2));
    assert_ne!(first, second);
    let o = Options {
        turn: Some(2),
        ..Options::default()
    };
    for format in FORMATS {
        let text = render(&t, format, &o).unwrap();
        // JSON escapes; compare on a few plain words of each prompt
        let words = |p: &str| p.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
        assert!(text.contains(&words(&second)), "{format}: turn 2's prompt");
        assert!(
            !text.contains(&words(&first)),
            "{format}: nothing of turn 1"
        );
    }
    // the review keeps the files turn 1 changed out of turn 2's export
    let whole = render(&t, "review", &Options::default()).unwrap();
    let one = render(&t, "review", &o).unwrap();
    assert!(whole.contains("hello.py") && !one.contains("hello.py"));
    assert_eq!(
        export_name("11111111-2222", "md", Some(2)),
        "11111111-turn-2.md"
    );
    assert_eq!(
        export_name("11111111-2222", "review", Some(3)),
        "11111111-turn-3.review.md"
    );
}

/// An export as the board, the HTTP API and `ccboard export --redact` make it.
fn exported(t: &Transcript, format: &str, who: &Identity) -> String {
    let mut report = Report::default();
    let out = render_redacted(t, format, &Options::default(), who, &mut report).unwrap();
    assert!(
        !report.summary().contains("hunter22"),
        "the report never repeats a secret"
    );
    out
}

#[test]
fn a_planted_env_secret_is_redacted_in_every_format() {
    // review STO-4: the assignment rule needs the name at a line's start, which the
    // rendered formats rarely keep (`+` in a diff, `> ` in a quote, a tag in HTML, `\n`
    // escaped in JSON); a short password is no random-looking token either
    let dir = common::TempDir::new();
    let mut log = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let line = |v: serde_json::Value| format!("{v}\n");
    log += &line(
        serde_json::json!({"type": "user", "timestamp": "2026-11-24T10:01:00.000Z",
        "message": {"role": "user", "content": "API_KEY=k3yvalue9\nput that in the env too"}}),
    );
    log += &line(
        serde_json::json!({"type": "assistant", "timestamp": "2026-11-24T10:01:01.000Z",
        "message": {"stop_reason": "tool_use", "content": [{"type": "tool_use", "id": "toolu_env",
            "name": "Edit", "input": {"file_path": "/Users/dev/demo/.env",
            "old_string": "SMTP_HOST=mail.example.org",
            "new_string": "SMTP_HOST=mail.example.org\nSMTP_PASSWORD=hunter22"}}]}}),
    );
    log += &line(
        serde_json::json!({"type": "user", "timestamp": "2026-11-24T10:01:02.000Z",
        "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_env",
            "content": "The file /Users/dev/demo/.env has been updated."}]},
        "toolUseResult": {"filePath": "/Users/dev/demo/.env",
            "oldString": "SMTP_HOST=mail.example.org",
            "newString": "SMTP_HOST=mail.example.org\nSMTP_PASSWORD=hunter22"}}),
    );
    let path = dir.join("mixed.jsonl");
    std::fs::write(&path, log).unwrap();
    let t = Transcript::load(&path).unwrap();
    let who = Identity::default();
    for format in FORMATS {
        let plain = render(&t, format, &Options::default()).unwrap();
        assert!(plain.contains("hunter22"), "{format}: the edit is exported");
        let out = exported(&t, format, &who);
        for secret in ["hunter22", "k3yvalue9"] {
            assert!(!out.contains(secret), "{format} keeps {secret}");
        }
    }
}

#[test]
fn a_secret_only_in_a_files_original_is_redacted_in_the_review() {
    // review STO-18: the review rebuilds a file's content before its first change from the
    // raw log's `originalFile` (the adapter drops it), so a secret only there skipped the
    // redaction of the transcript's strings, and its removed line ("-API_KEY=…") was
    // missed by the assignment rule's line-start anchor
    let dir = common::TempDir::new();
    let mut log = std::fs::read_to_string(fixtures().join("mixed.jsonl")).unwrap();
    let line = |v: serde_json::Value| format!("{v}\n");
    let file = "/Users/dev/demo/settings.env";
    log += &line(
        serde_json::json!({"type": "assistant", "timestamp": "2026-11-24T10:01:01.000Z",
        "message": {"stop_reason": "tool_use", "content": [{"type": "tool_use", "id": "toolu_w",
            "name": "Write", "input": {"file_path": file, "content": "DEBUG=0\n"}}]}}),
    );
    log += &line(
        serde_json::json!({"type": "user", "timestamp": "2026-11-24T10:01:02.000Z",
        "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_w",
            "content": format!("The file {file} has been updated.")}]},
        "toolUseResult": {"type": "update", "filePath": file, "content": "DEBUG=0\n",
            "originalFile": "API_KEY=s3cretpass7\nDEBUG=1\n"}}),
    );
    let path = dir.join("mixed.jsonl");
    std::fs::write(&path, log).unwrap();
    let t = Transcript::load(&path).unwrap();
    let plain = render(&t, "review", &Options::default()).unwrap();
    assert!(
        plain.contains("-API_KEY=s3cretpass7"),
        "the original's line is in the review's diff:\n{plain}"
    );
    let mut report = Report::default();
    let out = render_redacted(
        &t,
        "review",
        &Options::default(),
        &Identity::default(),
        &mut report,
    )
    .unwrap();
    assert!(!out.contains("s3cretpass7"), "the review keeps it:\n{out}");
    assert!(
        report
            .hits
            .iter()
            .any(|(rule, _, _)| rule == "secret-assignment"),
        "{report:?}"
    );
    // one turn of it, too
    let turn = t.events.last().unwrap().turn;
    let one = Options {
        turn: Some(turn),
        ..Options::default()
    };
    let out = render_redacted(&t, "review", &one, &Identity::default(), &mut report).unwrap();
    assert!(!out.contains("s3cretpass7"), "one turn's review keeps it");
}

#[test]
fn zero_lines_kept_is_one_and_never_a_panic() {
    // review STO-3: `--lines 0` made `limit - head` underflow in cut and html's diff
    let t = transcript("mixed");
    let zero = Options {
        lines: 0,
        ..Options::default()
    };
    for format in FORMATS {
        let out = std::panic::catch_unwind(|| render(&t, format, &zero));
        assert!(out.is_ok(), "{format} panicked with lines 0");
    }
    assert_eq!(
        ccboard_core::export::markdown::cut("a\nb\nc", Some(0)),
        "a\n… 2 lines omitted …"
    );
}

#[test]
fn the_review_shows_the_home_it_is_given_as_a_tilde() {
    // review STO-16: rel() read HOME while rendering; HOME=/ turned every "/" into "~",
    // and the expected files depended on the tester's home
    let dir = common::TempDir::new();
    let log = dir.join("outside.jsonl");
    let lines = [
        r#"{"type": "user", "cwd": "/Users/dev/demo", "timestamp": "2026-11-24T10:00:00.000Z", "message": {"content": "fix the other one"}}"#,
        r#"{"type": "assistant", "cwd": "/Users/dev/demo", "timestamp": "2026-11-24T10:00:01.000Z", "message": {"stop_reason": "tool_use", "content": [{"type": "tool_use", "id": "w1", "name": "Write", "input": {"file_path": "/Users/dev/other/a.py", "content": "x = 1\n"}}]}}"#,
        r#"{"type": "user", "cwd": "/Users/dev/demo", "timestamp": "2026-11-24T10:00:02.000Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "w1", "content": "File created"}]}}"#,
    ];
    std::fs::write(&log, lines.join("\n") + "\n").unwrap();
    let t = Transcript::load(&log).unwrap();
    let with = |home: Option<&str>| {
        let o = Options {
            home: home.map(str::to_string),
            ..Options::default()
        };
        render(&t, "review", &o).unwrap()
    };
    assert!(with(Some("/Users/dev")).contains("## ~/other/a.py"));
    let root = with(Some("/"));
    assert!(root.contains("## /Users/dev/other/a.py"), "{root}");
    assert!(with(None).contains("## /Users/dev/other/a.py"));
}
