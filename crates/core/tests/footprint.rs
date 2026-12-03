//! docs/SECURITY.md's tables are generated from the one table `ccboard audit` prints
//! (review SYS-24 = DOC-4, SYS-25, FOL-13 = DOC-5).
//!
//! `CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test footprint` rewrites them.

use std::path::PathBuf;

use ccboard_core::footprint::{Act, ROWS, markdown, resolve};

const BEGIN: &str = "<!-- generated from crates/core/src/footprint.rs";
const END: &str = "<!-- end of the generated part -->";

#[test]
fn security_md_holds_the_generated_tables() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/SECURITY.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let start = text.find(BEGIN).expect("the begin marker");
    let start = start + text[start..].find('\n').unwrap() + 1;
    let stop = text.find(END).expect("the end marker");
    let want = markdown();
    if std::env::var_os("CCBOARD_UPDATE_EXPECTED").is_some() {
        let new = format!("{}{want}{}", &text[..start], &text[stop..]);
        std::fs::write(&path, new).unwrap();
        return;
    }
    assert_eq!(
        &text[start..stop],
        want,
        "docs/SECURITY.md is stale: CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test footprint"
    );
}

#[test]
fn every_kind_is_there_and_paths_resolve() {
    for act in [Act::Read, Act::Write, Act::Delete, Act::Listen, Act::Send] {
        assert!(ROWS.iter().any(|r| r.act == act), "{act:?}");
    }
    assert_eq!(
        resolve("`~/.claude/sessions/<pid>.json`", "/c", "/a"),
        "/c/sessions/<pid>.json"
    );
    assert_eq!(resolve("`<app dir>/wake`", "/c", "/a"), "/a/wake");
    // the rows SECURITY.md was missing (review SYS-25, DOC-5)
    for path in [
        "server.json",
        "panes/<id>/",
        "rules.toml",
        "debug-log.on",
        ".settings.json.<pid>.tmp",
    ] {
        assert!(ROWS.iter().any(|r| r.path.contains(path)), "{path}");
    }
}
