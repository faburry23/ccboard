# Claude Code session log format (verified)

Copied on 2026-11-28 from the reference project's NOTES.md (sections 1–10 and "Drift detection").
This is the specification for the adapter in `crates/core/src/adapter/claude/`. Maintain it here:
when a real log shows a new shape, describe the shape (keys and types, never content) and add
a made-up fixture under `tests/fixtures/`. Names like `parser.py` below refer to the reference
implementation (the former Python tool, no longer available); the adapter is the implementation now.

Verified on 2026-11-24 against Claude Code **2.1.281** (a few lines from 2.1.286),
by surveying all 41 session logs under `~/.claude/projects/` (~31k lines, 0
malformed) plus the current hooks docs (code.claude.com/docs/en/hooks) and the
CLI binary. The survey looked only at keys, types, and counts; no content was
copied. The format is not a stable API, so the parser must tolerate unknown
`type`s and unknown keys everywhere.

## 1. File layout

```
~/.claude/projects/<encoded-cwd>/<session-id>.jsonl      # the session log
~/.claude/projects/<encoded-cwd>/<session-id>/tool-results/<id>.txt   # large outputs spilled to disk
~/.claude/projects/<encoded-cwd>/<session-id>/custom-title.json        # sometimes
~/.claude/projects/<encoded-cwd>/memory/                  # auto-memory, not a log
~/.claude/sessions/<pid>.json                             # one per live CLI process
```

- **Encoding:** every char that is not `[A-Za-z0-9-]` becomes `-`. Both `/` and
  `_` map to `-`, so `/Users/x/Desktop/claude_visual` becomes
  `-Users-x-Desktop-claude-visual`. The encoding can't be reversed. For the real
  project path, use the `cwd` field inside the log lines.
- The filename is always `<sessionId>.jsonl`. Every line in a file has the same
  `sessionId`, and no `uuid` appears in more than one file.
- **No subagent files anywhere.** No nested `.jsonl` exists, and `isSidechain`
  is `false` on all 20,766 lines that carry it. I couldn't observe subagent
  events in this data. The adapter labels an event `sidechain` when its line has
  `isSidechain: true`; it keeps no agent id (an event has no such field). That path
  is tested with made-up lines only.
  A sidechain `user` prompt (the task a subagent was given) is a `subagent_prompt`
  notice, never a turn of the session (review ADP-6).
- **Large tool outputs** go to `tool-results/*.txt`. The Bash
  `toolUseResult` then has `persistedOutputPath` / `persistedOutputSize`, and
  the `tool_result` content in the log is a truncated preview.
  ⚠ A byte mirror of the `.jsonl` alone will **not** contain those full outputs.
  See open question A.
- `~/.claude/sessions/<pid>.json` (bonus): `{pid, sessionId, cwd, startedAt,
  updatedAt, status, version, entrypoint, name, ...}` for each running CLI.
  The session locator can use it as a better fallback than "newest .jsonl".
  The live status reads three more of its fields: `status` (`busy`, `idle` or
  `waiting`), `waitingFor` (`permission prompt`, `input needed`, `dialog open`,
  while waiting) and `statusUpdatedAt` (ms since 1970 of the last change; when it
  is missing, `updatedAt` orders the files and dates the state).

## 2. Line types

Every line is a JSON object with `type`. Counts across all logs:

| type | count | relevant? | notes |
|---|---|---|---|
| `assistant` | 10043 | **yes** | model output, **one content block per line** (see §3) |
| `user` | 5036 | **yes** | prompts *and* tool results *and* meta/system-injected text |
| `attachment` | 4729 | some | context injections (`attachment.type`: `deferred_tools_record`, `environment`, `edited_text_file`, `date`, …); the adapter reads `queued_command`, `hook_success` and seven context types (§11) |
| `system` | 958 | some | `subtype`: `turn_duration`, `away_summary`, `scheduled_task_fire`, `local_command`, `stop_hook_summary`, `informational`, `compact_boundary`; the adapter reads three (§11) |
| `mode`, `permission-mode` | ~1.7k each | some | session state: the adapter reads `mode.mode` and `permission-mode.permissionMode` (§11) |
| `atis-latch` | ~1.7k | no | session state |
| `last-prompt`, `ai-title`, `custom-title`, `agent-name` | | header | `aiTitle` / `customTitle` work as a session title in `ccview sessions` |
| `file-history-snapshot`, `file-history-delta` | | no | checkpoint bookkeeping: `{type, messageId, snapshot: {messageId, trackedFileBackups, timestamp}, isSnapshotUpdate}`, no `uuid` and no top-level `timestamp` (the only time is `snapshot.timestamp`); 13 of the owner's 67 logs end with one (survey 2026-12-03, review ADP-3) |
| `queue-operation` | 279 | no | queued prompts while busy |
| `cost-state` | 78 | maybe | `totalCostUSD`, `totalLinesAdded/Removed`, `modelUsage` |

Common envelope on `user`/`assistant`/`system`/`attachment` lines:
`uuid, parentUuid, sessionId, timestamp (ISO-8601 "2026-11-24T15:14:19.928Z"),
cwd, gitBranch, version ("2.1.281"), entrypoint ("cli" | "claude-desktop"),
isSidechain, userType, slug`. `version` is where the meta file's Claude Code
version comes from.

The first lines of a file are usually `mode`, `permission-mode`, `atis-latch`,
and so on, not a `user` line. To find session metadata, scan forward.

## 3. Assistant lines

```json
{"type":"assistant","uuid":"…","parentUuid":"…","timestamp":"…","isSidechain":false,
 "requestId":"…","apiBlockIndex":0,
 "message":{"id":"msg_…","model":"…","role":"assistant","stop_reason":"tool_use",
            "usage":{…},"content":[ <exactly one block> ]}}
```

- **One API message is split across several lines**, one block each, sharing
  `message.id` with increasing `apiBlockIndex`. Out of 4,491 messages, 1,132
  have one line and the rest have 2–10. A typical message is
  thinking → text → tool_use. The parser should treat each line's blocks on
  their own; there's no need to merge.
- Block types seen:
  - `text`: `{type, text}`
  - `thinking`: `{type, thinking, signature}`. **85% have an empty
    `thinking` string** (redacted or signature only). `--include-thinking` can
    only show the ones that have text, and empty ones should be skipped.
  - `tool_use`: `{type, id, name, input, caller}`. `id` looks like `toolu_…`.
    `caller` is new and not in the brief: an object `{type}` (the fixtures use
    `{"type": "direct"}`); the adapter takes its `type`, or the value itself when it
    is a string, as `ToolCall.caller`.
  - `server_tool_use`: `{type, id, name, input}` (seen 2026-12-05). A tool the API runs
    itself (the `advisor`); `id` looks like `srvtoolu_…`. Its result comes as a block of
    its own, `<name>_tool_result`: `advisor_tool_result` is `{type, tool_use_id,
    content: {type, encrypted_content}}`. The adapter keeps the name only (a
    `server_tool` notice), never the input, and drops any `*_tool_result` block
    (keyed on the block type, so other server tools are taken too). Fixture:
    `server_tools.jsonl` (made up).
- `stop_reason`: `tool_use`, `end_turn`, `stop_sequence`, or `null`.
- `isApiErrorMessage: true` marks an API-error line. Show it as text. (An `error` key
  may come with it; the adapter does not read it, as the reference did not.)

## 4. User lines: four kinds

`message.content` is either a **string** or a **list of blocks**.

1. **Real human prompt:** string content, no `isMeta`, and `origin.kind ==
   "human"` (703 cases). Sometimes the content is a list of `text` blocks (and
   images) instead. Treat a list with no `tool_result` as a prompt too.
2. **Tool result:** list of `tool_result` blocks. See §5.
3. **Injected or meta text:** skip it, or show it dimmed:
   - `isMeta: true` (skill bodies, caveats, auto-continuation)
   - content starting with `<task-notification>` (`origin.kind ==
     "task-notification"`): background task completions and monitor events. Tags
     inside (owner's survey, 2026-12-03, 59 notifications): `<task-id>` and
     `<summary>` always; `<tool-use-id>` and `<status>` on a task's end (24: 15 Bash,
     9 Agent); `<event>` on a monitor's events (35); `<output-file>` (23); `<note>` (10)
     and `<result>` (5), which the adapter does not read. The line also carries
     `promptId`, `promptSource`, `queueSkipAttachments`, sometimes `turnOrigin`,
     `queueTranscriptOnly` and `slug`. A background agent's `<task-id>` is not its call's
     id; its `<tool-use-id>` is, so the adapter matches a notification by either (§6).
   - `<command-name>…`, `<local-command-stdout>…`, `<local-command-caveat>…`:
     slash commands. These are worth one dim line each ("/model").
   - `<bash-input>cmd</bash-input>`: a command run in bash mode (`! cmd`), then a
     line `<bash-stdout>…</bash-stdout><bash-stderr>…</bash-stderr>` with its output
     (owner's survey, 2026-12-03: one of each). The adapter makes them a `command`
     notice ("! cmd") and a `command_output` notice (stdout and stderr, the empty ones
     left out), not prompts (review ADP-2).
   - `<local-command-stderr>…`: a failed slash command's output, a `command_output`
     notice. **Unverified:** not in the owner's logs; from the review's reading of
     Claude Code. A line starting with `<bash-stderr>` alone is handled the same way and
     is unverified too.
   - `<system-reminder>…</system-reminder>` at the start of a text (3 in the owner's
     logs): injected by Claude Code, a `system_reminder` notice each; the text after
     them, if any, is the prompt. The messages pane does not show them.
4. **Compaction summary:** `isCompactSummary: true, isVisibleInTranscriptOnly:
   true`. This is the post-compaction summary text. Not a prompt.

**Prompts typed while the model is working** are not `user` lines. They're
`attachment` lines with `attachment.type == "queued_command"`,
`commandMode: "prompt"`, `humanTurn: true`, `origin.kind: "human"`, and the text
in `attachment.prompt` (25 across the logs, all strings). A list of blocks there (text
and a pasted image, not seen yet) is read like a list prompt; any other shape is counted
as `attachment:queued_command` drift (review ADP-10). Background-task
notices can also arrive as `queued_command` with
`commandMode: "task-notification"`. The parser turns them into
`UserPrompt(queued=True)` / `Notice`. This was found by parsing this very
session.

Other flags seen: `toolDenialKind`, `interruptedMessageId`, `promptId`,
`sourceToolUseID`, `permissionMode`.

## 5. Tool results

```json
{"type":"user","message":{"role":"user","content":[
   {"type":"tool_result","tool_use_id":"toolu_…","content": "…" | [blocks], "is_error": true}]},
 "toolUseResult": { …structured, per tool… }, "sourceToolAssistantUUID":"…"}
```

- One `tool_result` per line in practice (4,189 results for 4,189 calls).
- A call can get a second `tool_result` (an interruption after the real result;
  seen once, 2.1.281: `is_error: true`, string `content` and string `toolUseResult`).
  The parser turns it into a `Notice`, never a second `ToolResult`.
- **`is_error` is reliable.** Cross-checked against all 4,189 results:
  - Every `Exit code N` Bash result has `is_error: true` (104 of 104).
  - Permission denials, user rejections, `<tool_use_error>`, network errors,
    and working-dir errors are all `true` too.
  - `is_error` is **absent only on successful results** of non-Bash tools
    (Edit/Write/Read/MCP). Treat a missing value as false. Bash always sets it
    explicitly.
  - The `PostToolUseFailure` hook is a separate notification channel. It
    doesn't change the log, and ccview doesn't need it.
- **A non-zero exit is not always an error.** Bash sets
  `toolUseResult.returnCodeInterpretation` for benign non-zero exits, and these
  have `is_error: false`. Seen: "No matches found" (grep, 45), "Files differ"
  (diff/cmp, 3), and "Some directories were inaccessible" (find, 2). The
  commands view should show these neutral or dim, **not red**.
- Error kinds, told apart by `content` prefix: `Exit code N` (command
  failed); `Permission for this action was denied…` / `The user doesn't want
  to proceed…` (denied); `<tool_use_error>` (bad tool call); anything else
  (tool/network error).
- `content` is a string in 95% of cases. Otherwise it's a list of `text` /
  `image` / `tool_reference` blocks. Join the text blocks and use a
  placeholder for images.
- When `is_error` is true, `toolUseResult` is usually the **string**
  `"Error: …"` or `"User rejected tool use"`. So **`toolUseResult` can be a
  dict, a list, or a string.**
- `toolUseResult` is richer than `content` and is what the views should use:

| tool | `toolUseResult` keys |
|---|---|
| Bash | `stdout, stderr, interrupted, isImage, noOutputExpected`, optional `returnCodeInterpretation, backgroundTaskId, persistedOutputPath, persistedOutputSize, timedOutAfterMs, bashEditDiff` |
| Edit | `filePath, oldString, newString, originalFile, structuredPatch, userModified, replaceAll` |
| Write | `type ("create"/"update"), filePath, content, structuredPatch, originalFile, userModified` |
| Read | `type, file` |
| WebFetch / WebSearch | `url, code, bytes, durationMs, result` / `query, results, durationSeconds` |

- **No exit code field for Bash.** It appears only as the `Exit code N` prefix
  in `content` on errors. A successful result means exit code 0.
- **Duration:** there's no per-tool duration field. Compute it as
  `result.timestamp − tool_use line timestamp`. A `system`/`turn_duration`
  line gives whole-turn time.
- `structuredPatch` (Edit/Write) holds ready-made hunks. I'll still diff with
  `difflib` from `input`, so diffs render while the call is still running.
  `originalFile` lets Write show a real diff when it overwrites a file
  (`type: "update"`).

## 6. Tool inputs (confirmed)

| tool | input keys (count seen) |
|---|---|
| Bash | `command` (3466), `description`, `timeout`, `run_in_background` |
| Edit | `file_path, old_string, new_string, replace_all` (96) |
| Write | `file_path, content` (266) |
| Read | `file_path`, `offset`, `limit`, `pages` |
| Agent | `description`, `subagent_type`, `prompt`, `run_in_background` (9 background launches, owner's survey 2026-12-03) |
| others seen | `WebSearch, WebFetch, ToolSearch, Skill, AskUserQuestion, CronCreate/Delete/List, TaskStop, Monitor, Artifact, mcp__*` |

**AskUserQuestion** (surveyed 2026-11-25, 13 calls in local logs): input
`questions: [{question, header, multiSelect, options: [{label, description, preview?}]}]`.
The result's `content` is a string; `toolUseResult` has `questions` (same shape),
`answers: {question text: answer text}` and `annotations: {question: {preview}}`.
The parser keeps `answers` in `ToolResult.data` (the `questions` pane shows them).

**Background agents** (owner's survey, 2026-12-03): an `Agent` call whose
`run_in_background` is the **string** `"true"` in every real launch (9 of 9; the
adapter also takes JSON `true`, and `"false"` is false). Its block has a `caller:
{type}` key like every call. The launch answers at once: a `tool_result` whose content
is a list of `text` blocks ("Async agent launched successfully…"), or a string with
`is_error: true` when the launch failed. The agent's end comes later as a
`<task-notification>` (§4) whose `<tool-use-id>` is the call's id and whose `<status>`
says `completed` or `failed`. The adapter emits a `BackgroundStart` with
`background_kind: Agent` and `task_id` = the call's id on a successful launch, and the
notification's `BackgroundEvent` carries `tool_use_id`, so the background slice ends
the right task (review LEAD-1).

**The flag is not always there** (owner's note 4; survey of 2026-12-08, keys and types
only): newer Claude Code launches agents in the background without `run_in_background`
(10 such launches against 9 with the flag). Such a launch's result line has
`toolUseResult: {isAsync: bool, status, agentId, description, resolvedModel, prompt,
outputFile, canReadOutputFile}`, and its text starts "Async agent launched". The adapter
takes any of the three signs: the input flag, `toolUseResult.isAsync` true (kept in
`DATA_KEYS`), or that text. A foreground agent's result is its report. Fixture: the
last Agent call of `agents.jsonl` (made up), launched without the flag and still running.

`MultiEdit` and `NotebookEdit` don't appear. I'll handle `MultiEdit` (`edits:
[{old_string,new_string}]`) defensively, since it's cheap.

**Bash can also edit files** (`toolUseResult.bashEditDiff` on 658 results,
e.g. `sed -i`). This is out of scope for now, but it could feed the diffs pane
later.

## 7. To-do list: differs from the brief

- **No to-do tool call appears in any of the 41 logs.** `TodoWrite`,
  `TaskCreate`, `TaskUpdate`, and `TaskList` were never called. Both
  mechanisms do exist in the 2.1.281 binary:
  - `TodoWrite`: input `{todos: [{content, status, activeForm}]}`, with
    `status` ∈ `pending | in_progress | completed`. Result `toolUseResult`:
    `{oldTodos, newTodos}`. Each call carries the **whole list**, so the
    latest call is the full state.
  - `TaskCreate` / `TaskUpdate` / `TaskGet` / `TaskList` (newer "tasks"
    system, gated by `CLAUDE_CODE_ENABLE_TASKS`): `TaskCreate` has `subject`,
    `description`, `activeForm`; `TaskUpdate` has `taskId`, `status` (also
    `deleted`), `subject`, `owner`, `addBlocks`, `addBlockedBy`, `metadata`.
    These are **incremental**, so the list has to be rebuilt by replaying
    creates and updates. Task ids come from the create *result*.
- **Why no logs have them (from the binary's gate logic):** the to-do tools
  are on by default only for older models (the Sonnet 4.x / Haiku 4.5 family)
  or when `CLAUDE_CODE_ENABLE_TODO_TOOLS=true`. When they're on,
  `CLAUDE_CODE_ENABLE_TASKS` (default true) picks `TaskCreate`/`TaskUpdate`/
  `TaskGet`/`TaskList`. Setting it to `false` picks `TodoWrite`. **With
  current models and default settings, the to-do list is off,** so
  `ccview todos` will stay empty unless the user sets the env var. The README
  must say this.
- Plan: support both. `TodoWrite` replaces the list. `TaskCreate`/`TaskUpdate`
  patch a dict keyed by id. Both emit `TodoUpdate(items)`. **Neither is tested
  against a real log yet.** I need one real session that uses the to-do list
  for fixtures (open question B).

## 8. Compaction, resume, /clear

- **Compaction (observed, 1 case, auto-triggered): same file, same session
  id.** The log is **appended, not rewritten**. Lines in order:
  1. `system` with `subtype: "compact_boundary"`, `parentUuid: null`,
     `logicalParentUuid`, and `compactMetadata` (`trigger`, `preTokens`,
     `postTokens`, `preservedSegment`, …)
  2. a couple of `attachment` lines
  3. a `user` line with `isCompactSummary: true`

  Old history stays in the file, so the tailer's byte offsets stay valid. The
  views should draw a "── compacted ──" divider.
- **Resume (docs + data):** the docs say `--resume`/`--continue` keep the same
  `session_id` and `transcript_path`, and SessionStart fires with
  `source: "resume"`. The data agrees: no file has more than one session id,
  and no uuids are duplicated across files. So a resume **appends to the
  existing file**. The tailer just keeps going; the locator sees the same path.
- **`--fork-session`:** SessionStart `source: "fork"`. Presumably a new id and
  file. Not observed.
- **`/clear` (verified in 2 real logs, 2026-11-25):** a new session id and a
  new log file; its first user line is the `/clear` command itself. The hook
  fires with `source: clear`, the pointer moves, views switch to the empty new
  session, the old archive stays.
- → I'll confirm fork and `/clear` live during Milestone 5 (session
  switching).

## 9. SessionStart hook input (docs)

JSON on stdin:

```json
{"session_id": "…", "transcript_path": "/Users/…/.claude/projects/…/<id>.jsonl",
 "cwd": "…", "hook_event_name": "SessionStart",
 "source": "startup|resume|clear|compact|fork",
 "permission_mode": "…", "scratchpad_dir": "…", "prompt_id": "… (absent at start)",
 "agent_id": "… (subagents only)", "agent_type": "…"}
```

- Matchers: `startup`, `resume`, `clear`, `compact`, `fork`. ccview should
  register **without a matcher** (or `startup|resume|clear|fork`). Compact
  keeps the same path, so it's harmless.
- Exit 0 means success. Other codes are non-blocking errors, and stderr is
  shown to the user. SessionStart **cannot block**. The default timeout is
  600 s, so ccview should set `"timeout": 5`. Anything the hook prints to
  stdout on exit 0 is added to the model's context. **The hook must print
  nothing.**
- Registration (user `~/.claude/settings.json`):

```json
{"hooks": {"SessionStart": [{"hooks": [
  {"type": "command", "command": "ccview-hook", "timeout": 5}
]}]}}
```

### SessionEnd hook input (from Claude Code's docs, not yet seen in a real run)

Registered by ccboard since the follow plan's FLW-1 (2026-12-05). Sent on `/exit`, `/clear`
(for the session being left; the new one gets a SessionStart with `source: "clear"`),
logout and other ends. The common fields, plus `reason`:

```json
{"session_id": "…", "transcript_path": "/Users/…/.claude/projects/…/<id>.jsonl",
 "cwd": "…", "hook_event_name": "SessionEnd",
 "reason": "clear|logout|prompt_input_exit|other"}
```

- It cannot block the end; its stdout is not added to anything. ccboard writes
  `<app dir>/sessions/<id>.ended` (`{"time", "pids"}`: the time, and the process ids above
  the hook, one of them the Claude Code process that ended) and touches `wake`; the pointer
  is left as it is. A running process counts as ended only when the mark names it (a
  session resumed in a second process ends there only; owner's note 29); a mark holding
  only a time (written before) counts for any process started before it.
- `Notification` and `Stop` carry the same common fields (`session_id`,
  `transcript_path`, `cwd`): the hook writes a pointer (`"late": true`) from them for a
  session that has none.
- To check it against a real run: point the `SessionEnd` hook at `tee /tmp/end.json` for
  one `/exit`, then paste the input here with the private paths cut.

## 10. Differences from the brief (summary)

1. Assistant messages are split one block per line (same `message.id`).
2. `user` lines mix prompts, tool results, meta injections, slash commands,
   task notifications, and compaction summaries. Prompts need filtering by
   `isMeta` / `origin.kind` / tag prefix.
3. `is_error` is reliable but absent on non-Bash successes. Benign non-zero
   exits (`returnCodeInterpretation`) are not errors. `toolUseResult` can be
   a dict, list, or string. Bash has no exit-code field and no duration field.
4. Large outputs are spilled to `<session-id>/tool-results/*.txt` and aren't
   in the `.jsonl`.
5. No to-do tool and no sidechain lines appear in real logs. The to-do tools
   are **off by default for current models** (`CLAUDE_CODE_ENABLE_TODO_TOOLS`).
6. Project dir encoding is lossy (`_` → `-`). Use `cwd` from the log instead.
7. Most thinking blocks are empty (signature only).
8. Bonus: `~/.claude/sessions/<pid>.json` lists live sessions with `cwd` and
   `status`.

## 11. Shapes the adapter reads

What `crates/core/src/adapter/claude` takes from each line, and the event it makes.
Anything not listed is ignored (or counted as drift, below).

| line (or attachment type) | keys read | event |
|---|---|---|
| every line | `sessionId`, `cwd`, `version`, `gitBranch`, `customTitle` (wins), `aiTitle`, top-level `timestamp` | `SessionMeta` |
| every event's line | `timestamp`, `isSidechain`, `uuid` | the event's `ts`, `sidechain`, `uuid` |
| `assistant` | `message.{content, stop_reason, model, usage}`, `apiBlockIndex`, `isApiErrorMessage` | `AssistantText`, `Thinking`, `ToolCall` (`id`, `name`, `input`, `caller`), `Usage` (on the message's first line) |
| `assistant` `server_tool_use` | `name` (never `input`) | a `server_tool` notice; a `*_tool_result` block: nothing (§3) |
| `user`, list with `tool_result` | `tool_use_id`, `content`, `is_error`, `toolUseResult` | `ToolResult`; `TodoUpdate` and `BackgroundStart`/`BackgroundEvent` when the call implies one (§6, §7) |
| `user`, text | `message.content`, `isMeta`, `isCompactSummary`, the tags of §4 | `UserPrompt` or a `Notice` |
| `attachment` `queued_command` | `prompt` (string or blocks), `timestamp` | as `user` text, `queued` |
| `attachment` `hook_success` | `content` (the to-do carry-over) | `TodoUpdate` (carried) |
| `attachment` `model` | `identity.{modelId, marketingName}` | `ContextInfo` Model |
| `attachment` `skill_listing` | `names[]` | `ContextInfo` Skills |
| `attachment` `invoked_skills` | `skills[].name` | `ContextInfo` SkillUsed |
| `attachment` `mcp_instructions_delta` | `addedNames[]`, `removedNames[]` | `ContextInfo` Mcp |
| `attachment` `agent_listing_delta` | `addedTypes[]`, `removedTypes[]` | `ContextInfo` Agents |
| `attachment` `instructions` | `files[].{path, type}` | `ContextInfo` Instructions |
| `attachment` `environment` | `snapshot` (its plain values; not `scratchpadDirectory`) | `ContextInfo` Environment |
| `mode` | `mode` | `ContextInfo` Mode |
| `permission-mode` | `permissionMode` | `ContextInfo` Permission |
| `cost-state` | `totalCostUSD`, `totalLinesAdded`, `totalLinesRemoved`, `modelUsage`, `totalAPIDuration`, `totalDuration` | `CostState` |
| `system` `local_command` | `content` (the §4 command tags) | a `command` or `command_output` notice |
| `system` `compact_boundary` | `compactMetadata.{trigger, preTokens, postTokens}` | `Compaction` |
| `system` `turn_duration` | `durationMs` | a `turn_duration` notice |

## Drift detection (2026-11-26)

The adapter is strict only in tests. At runtime it counts what it did not understand
in `Skipped` (`ClaudeAdapter::skipped()`), by kind: `line:<type>` (an unknown line type
that carries a `message`), `block:<type>` (a content block other than text, thinking,
redacted_thinking, tool_use in assistant lines, or text, image, tool_result in user
lines), `attachment:queued_command` (a queued prompt that is neither a string nor a list
of blocks), `orphan-result` (a result for a call never seen), `second-result` (§5's
duplicate that is neither an error nor an interruption), `bad-json`, and
`adapter-error` (a panic while reading the line). Each kind keeps up to three shapes:
keys and JSON types, never values. The errors pane shows one "⚠ log format" entry with
the total and the top kinds, and the context pane a line under environment. On
2026-11-26 every local log gave zero, and again on 2026-12-03 (67 logs, the opt-in
`real_logs` test). A non-zero count after a Claude Code update is the cue to survey the
logs (as above) and update the adapter and this file.

