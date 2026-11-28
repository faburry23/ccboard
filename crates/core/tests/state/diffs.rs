use ccboard_core::state::Slice;
use ccboard_core::state::diff::DiffKind;
use serde_json::json;

use super::{events_of, state_of, state_of_events};

#[test]
fn edit_uses_claude_codes_patch_once_result_arrives() {
    let (state, deltas, _) = state_of("mixed.jsonl");
    let first = deltas.iter().find(|d| {
        d.slice == "diffs"
            && matches!(&d.op, ccboard_core::state::Op::Upsert { key, .. } if key == "toolu_edit1")
    });
    let ccboard_core::state::Op::Upsert { value, .. } = &first.unwrap().op else {
        unreachable!()
    };
    assert_eq!(value["running"], true);
    assert_eq!(
        value["files"][0]["approximate"], true,
        "before the result: from the call's input"
    );
    assert_eq!(
        (
            value["files"][0]["added"].as_u64(),
            value["files"][0]["removed"].as_u64()
        ),
        (Some(1), Some(1))
    );
    let after = &state.diffs.get("toolu_edit1").unwrap().files[0];
    assert!(!after.diff.approximate);
    assert_eq!(
        after.diff.hunks[0].lines,
        [" import sys", "-print('helo')", "+print('hello')"]
    );
    assert_eq!(
        (after.diff.hunks[0].old_start, after.diff.kind),
        (1, DiffKind::Edit)
    );
}

#[test]
fn write_create_and_bash_edit() {
    let (state, _, _) = state_of("mixed.jsonl");
    let create = &state.diffs.get("toolu_write1").unwrap().files[0];
    assert_eq!((create.diff.kind, create.added), (DiffKind::Create, 2));
    assert!(
        create
            .diff
            .content
            .as_deref()
            .unwrap()
            .contains("assert True")
    );
    let sed = &state.diffs.get("toolu_sed").unwrap().files;
    assert_eq!(sed.len(), 1);
    assert!(sed[0].diff.path.ends_with("hello.py"));
    assert_eq!(
        (sed[0].diff.kind, sed[0].added, sed[0].removed),
        (DiffKind::Bash, 1, 1)
    );
    assert!(
        state.diffs.get("toolu_bash_ok").is_none(),
        "a plain command is not a file change"
    );
}

#[test]
fn overwrite_uses_patch() {
    let events = events_of(vec![
        json!({"type": "user", "message": {"content": "go"}}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "x", "name": "Write", "input": {"file_path": "a.py", "content": "x = 2\n"}}]}}),
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "x", "content": ""}]},
               "toolUseResult": {"type": "update", "filePath": "a.py", "content": "x = 2\n",
                                 "structuredPatch": [{"oldStart": 1, "oldLines": 1, "newStart": 1, "newLines": 1, "lines": ["-x = 1", "+x = 2"]}]}}),
    ]);
    let (state, _, _) = state_of_events(events);
    let d = &state.diffs.get("x").unwrap().files[0];
    assert_eq!(
        (d.diff.kind, d.added, d.removed),
        (DiffKind::Overwrite, 1, 1)
    );
}

#[test]
fn user_modified_mark() {
    let (state, _, _) = state_of("usermod.jsonl");
    assert!(state.diffs.all().any(|d| d.user_modified));
}

#[test]
fn snapshot() {
    let (state, _, _) = state_of("mixed.jsonl");
    insta::assert_json_snapshot!("diffs", state.diffs.snapshot());
}
