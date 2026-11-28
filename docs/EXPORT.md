# Exports

`ccboard export` writes a session as Markdown (`md`), self-contained HTML (`html`),
JSON (`json`) or a pull-request-style review (`review`). Redaction (`--redact`) replaces
secrets and anonymizes the home folder, user, host and e-mail addresses, and writes a
report that never repeats a secret.

## Checked against the reference implementation

The Markdown and review outputs are compared, line for line, with the previous
implementation's output for the same fixtures (`tests/expected/reference/`, made on
2026-11-28 with `TZ=UTC`), in `crates/core/tests/export.rs`. They match after these
documented differences:

| What | Here | Reference |
|---|---|---|
| Times | UTC | the machine's local time zone |
| Product name | "Exported by ccboard", "from ccboard" | the previous product's name |
| Export time | left out of the comparison | (differs on every run) |
| Trailing spaces | ignored by the comparison | |

The HTML output has the same structure and text, with these differences:

- No syntax colours in code blocks (the reference used a Python highlighter); code is
  escaped the same way (`&`, `<`, `>`) and ends with a newline as before.
- Answers and notes are rendered from Markdown by `pulldown-cmark`; raw HTML is shown as
  text. Table markup differs in whitespace only.

The JSON output is not compared: it carries this app's event model (PLAN Appendix A)
in its wire form, with `kind` naming the variant, durations in milliseconds, and
`diffs` on file-changing results instead of the raw tool data. Its format name is
`ccboard-events/1`.

One addition: turn timing notices (`turn_duration`), which the reference did not parse,
are left out of every format.

`CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test export` rewrites this app's
expected files (`tests/expected/<fixture>.<format>`) after an intended change.
