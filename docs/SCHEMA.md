# Database schema

Generated from the code (`crates/core/src/store/db.rs`); a test fails when it is stale.
Schema version 1. The file is `<app dir>/ccboard.sqlite`.
`ccboard reindex` rebuilds these tables from the archive: `sessions`, `turns`, `prompts`, `answers`, `calls`, `files`, `file_versions`, `tests`, `findings`, `fts_prompts`, `fts_answers`, `fts_commands`, `fts_paths`. The others
(notes, bookmarks, layouts, settings, approvals, `fts_notes`, built from the notes, and
`schema_version`) are the user's and stay.
Migrations run forward only, each in one transaction that adds one `schema_version` row;
nothing is ever migrated back.
Query it with `ccboard query "<sql>"` (read-only).

## schema_version

One row per migration applied.

| column | type | meaning |
|---|---|---|
| `version` | INTEGER | The schema version after the migration. |

## sessions

One row per archived session.

| column | type | meaning |
|---|---|---|
| `id` | TEXT | The session id (the log's file name). |
| `project` | TEXT | The folder Claude Code ran in (`cwd`). |
| `title` | TEXT | The session's title (custom title, else the AI title). |
| `claude_version` | TEXT | The Claude Code version that wrote the log. |
| `git_branch` | TEXT | The git branch at the start. |
| `started` | TEXT | UTC time of the first line (ISO 8601). |
| `last_update` | TEXT | UTC time of the last line (ISO 8601). |
| `size` | INTEGER | Bytes of the archived log when it was indexed. |
| `turns` | INTEGER | Number of turns (prompts). |
| `cost` | REAL | Claude Code's last saved total cost in US dollars. |
| `archive` | TEXT | Path of the archived log. |

## turns

One row per turn.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `turn` | INTEGER | The turn number, from 1. |
| `prompt` | TEXT | The prompt (first 500 characters; the prompts table has all of it). |
| `started` | TEXT | UTC time of the prompt. |
| `duration_ms` | INTEGER | Milliseconds from the prompt to the turn's last call, result or answer. |
| `commands` | INTEGER | Bash commands. |
| `failed` | INTEGER | Bash commands that failed (denials and interruptions are not failures). |
| `edits` | INTEGER | Edit, Write, MultiEdit and NotebookEdit calls. |
| `tools` | INTEGER | Other tool calls. |
| `errors` | INTEGER | Results that were errors. |
| `tests_ok` | INTEGER | 1 when the turn's last test run passed, 0 when it failed, empty when none ran. |
| `tests_failed` | INTEGER | Failed tests in the last run, when it failed. |
| `output_tokens` | INTEGER | Output tokens. |
| `cost` | REAL | Estimated cost in US dollars at the session's own rates. |

## prompts

Every prompt, in full.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `turn` | INTEGER | The turn it started. |
| `seq` | INTEGER | Its log line. |
| `text` | TEXT | The prompt as typed. |

## answers

Every final answer Claude wrote (not progress notes, not API errors).

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `turn` | INTEGER | The turn. |
| `seq` | INTEGER | Its log line. |
| `text` | TEXT | The answer. |

## calls

Every tool call with how it ended.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `id` | TEXT | The call id (`toolu_…`). |
| `turn` | INTEGER | The turn. |
| `seq` | INTEGER | The log line of the call. |
| `tool` | TEXT | The tool's name. |
| `summary` | TEXT | One line saying what the call does, e.g. `$ uv run pytest -q`. |
| `command` | TEXT | The full command (Bash only). |
| `status` | TEXT | running, stale, ok, error, note, denied or interrupted. |
| `duration_ms` | INTEGER | Milliseconds from call to result. |
| `exit_code` | INTEGER | Bash exit code, when known. |
| `output_head` | TEXT | The first 3 lines of the output, each cut at 1,000 characters. |
| `output_tail` | TEXT | The last 5 lines of the output, each cut at 1,000 characters. |

## files

Every file a session read or changed.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `path` | TEXT | The file (absolute). |
| `reads` | INTEGER | Read calls. |
| `edits` | INTEGER | Successful Edit, Write and MultiEdit calls. |
| `by_command` | INTEGER | Bash commands that changed it. |
| `created` | INTEGER | 1 when Claude created it. |
| `last_turn` | INTEGER | The turn of its latest change (or read). |

## file_versions

Every change Claude made to a file.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `path` | TEXT | The file. |
| `turn` | INTEGER | The turn. |
| `seq` | INTEGER | The log line of the result. |
| `call_id` | TEXT | The call that made the change. |
| `kind` | TEXT | edit, create, overwrite, write or bash. |
| `added` | INTEGER | Lines added. |
| `removed` | INTEGER | Lines removed. |
| `user_modified` | INTEGER | 1 when Claude Code says the user changed the file after this edit. |

## tests

Every test run found in a Bash command.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `call_id` | TEXT | The Bash call. |
| `turn` | INTEGER | The turn. |
| `seq` | INTEGER | The log line of the result. |
| `framework` | TEXT | pytest, unittest, jest, vitest, cargo, go or npm. |
| `command` | TEXT | The command's first line. |
| `passed` | INTEGER | Tests passed. |
| `failed` | INTEGER | Tests failed. |
| `skipped` | INTEGER | Tests skipped or ignored. |
| `errors` | INTEGER | Errors outside tests. |
| `ok` | INTEGER | 1 when a summary was found and nothing failed. |
| `failing` | TEXT | Names of failing tests, one per line. |

## findings

Everything the watchers noticed.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `turn` | INTEGER | The turn. |
| `seq` | INTEGER | The log line it is about. |
| `kind` | TEXT | danger, secret or claim. |
| `level` | TEXT | danger, caution or info. |
| `text` | TEXT | What was noticed (never a secret's value). |
| `detail` | TEXT | More detail. |
| `call_id` | TEXT | The call (or the prompt's or answer's uuid) it is about. |

## notes

The user's notes, one text per session.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `text` | TEXT | The notes. |
| `updated` | REAL | Seconds since 1970 of the last change. |

## bookmarks

Turns (and lines) the user bookmarked.

| column | type | meaning |
|---|---|---|
| `session_id` | TEXT | The session. |
| `turn` | INTEGER | The turn. |
| `line` | INTEGER | A log line in the turn, when one was marked. |
| `label` | TEXT | What it was about. |
| `time` | REAL | Seconds since 1970 when it was made. |

## layouts

Saved board layouts by name (`last` is saved on every change).

| column | type | meaning |
|---|---|---|
| `name` | TEXT | The layout's name. |
| `tree` | TEXT | The layout tree as JSON (PLAN 9.3). |
| `updated` | REAL | Seconds since 1970 of the last save. |

## settings

Settings the user changed (defaults are not stored).

| column | type | meaning |
|---|---|---|
| `key` | TEXT | The setting. |
| `value` | TEXT | Its value as JSON. |

## approvals

Commands the user approved by hand at a permission prompt.

| column | type | meaning |
|---|---|---|
| `time` | REAL | Seconds since 1970. |
| `project` | TEXT | The session's folder. |
| `command` | TEXT | The command. |

## fts_prompts

Full-text search over prompts (FTS5).

| column | type | meaning |
|---|---|---|
| `text` | any | The searchable text. |
| `session_id` | any | The session. |
| `turn` | any | The turn. |
| `seq` | any | The log line. |

## fts_answers

Full-text search over answers (FTS5).

| column | type | meaning |
|---|---|---|
| `text` | any | The searchable text. |
| `session_id` | any | The session. |
| `turn` | any | The turn. |
| `seq` | any | The log line. |

## fts_commands

Full-text search over Bash commands (FTS5).

| column | type | meaning |
|---|---|---|
| `text` | any | The searchable text. |
| `session_id` | any | The session. |
| `turn` | any | The turn. |
| `seq` | any | The log line. |

## fts_paths

Full-text search over changed file paths (FTS5), one row per change.

| column | type | meaning |
|---|---|---|
| `text` | any | The searchable text. |
| `session_id` | any | The session. |
| `turn` | any | The turn. |
| `seq` | any | The log line. |

## fts_notes

Full-text search over notes (FTS5).

| column | type | meaning |
|---|---|---|
| `text` | any | The searchable text. |
| `session_id` | any | The session. |
| `turn` | any | The turn. |
| `seq` | any | The log line. |

## Indexes

| index | table | columns |
|---|---|---|
| `file_versions_path` | `file_versions` | path |
| `findings_session` | `findings` | session_id |
