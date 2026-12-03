# Exports

`ccboard export` writes a session as Markdown (`md`), self-contained HTML (`html`),
JSON (`json`) or a pull-request-style review (`review`). Redaction replaces secrets and
anonymizes the home folder, user, host and e-mail addresses. It cannot promise to catch
everything: read the export before you share it.

## Options (`ccboard export [SESSION]`)

| Option | What |
|---|---|
| `SESSION` | a session id, an id prefix or a log path; without it, the current folder's session (`--project DIR` for another folder's) |
| `--format md\|html\|json\|review` | the format (default `md`) |
| `-o FILE` | the output file, `-` for standard output; default `ccboard-<UTC time>-<id8>.<format>` (`.review.md` for a review) in the current folder |
| `--only commands\|diffs\|conversation` | one stream only |
| `--lines N` | lines kept of a long output or diff, its head and tail (default 40, at least 1) |
| `--full` | whole outputs and diffs, not cut |
| `--include-thinking` | Claude's thinking that has text |
| `--redact` | redact; also writes `<FILE>.redact.txt`, the report of what was replaced (rule, line or "log", the first characters), never the secrets |

One turn only (phase 9.3d) is an export from the board: its prompt, commands, diffs and
answer, named `<id8>-turn-<N>.<format>`.

## Where redaction is on

| Entry point | Default |
|---|---|
| the board's export screen | on ("Redact secrets" is ticked; unticked, it warns) |
| the HTTP API, `GET /api/export/<id>?format=&full=&turn=&redact=` (the token as a bearer token) | on; `redact=0` turns it off |
| `ccboard export` | off: it writes a file on this machine; `--redact` turns it on |

Every entry point redacts the same way: first the strings of the log (prompts,
commands, inputs, outputs, notes), then the rendered text (review STO-4).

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
