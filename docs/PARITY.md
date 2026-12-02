# Parity with the previous tool

Step 3.7 of the plan: every row of the previous tool's "Single views" and "Keys" tables has a
pane or a key here, or a reason why not. Checked 2026-11-28.

## Views

| View | Here | Notes |
|---|---|---|
| messages | messages pane | prompts and answers as Markdown, notes on `n`, slash commands, notices |
| commands | commands pane | first 3 command lines, last 5 output lines, status, duration (progress notes moved to messages, owner 2026-11-30); a rule per turn ("turn N · prompt", click selects the turn) |
| diffs | diffs pane | a rule per turn as in commands; no syntax colours yet (lines are coloured by kind) |
| turns | turns pane | |
| todos | to-dos pane | sort is `o` here (`s` is the sessions screen) |
| files | files pane | the project tree, a preview read from the folder (512 KB), `t`, `v`, `h`; versions are listed, not previewed one by one |
| cost | cost pane | |
| tasks | tasks pane | Enter or a double-click shows the last 40 lines of its output, read every second |
| errors | errors pane | |
| web | web pane | links open in a new tab; in the desktop app, in the system browser |
| tests | tests pane | |
| git | git pane | read after tool results, not every 5 s (Decisions log) |
| timeline | timeline pane | |
| context | context pane | skills used are not tagged with their turn |
| system | system pane | |
| notes | notes pane | saved in the database, not next to the archive |
| play | not yet | the runner and snake are phase 5 (step 5.1) |
| questions | questions pane | |
| recap | recap pane | |
| history | history pane | a row (click or Enter) shows that change's diff under the list |
| all | layout presets | `one`, `two`, `four`, `eight`, `twelve`, `default` and the saved layouts, from the pane menu (`Ctrl+p` → Load layout…), replace a combined view. The presets are rows first, so a horizontal divider spans its whole row. For a divider that spans one column only, build from the middle pane with Add pane…: left/right make a column; up/down split inside it (additions.md 9.6) |

## Keys

| Key | Here | Notes |
|---|---|---|
| click, `g` | click | a click selects; there is no separate `g` |
| double-click, `enter` | double-click, `Enter` | `expand` |
| `[` / `]` | `[` / `]` | `prev_turn` / `next_turn`, sent to other clients too |
| `/` | `/` | `filter`; Escape clears; marks every match, a folded entry shows its first matching line (9.9a); Enter / Shift+Enter, `find_next` / `find_prev` step through them with a counter (9.9b); the reference only hides |
| `End` / `f` | `End` / `f` | End: the focused pane; `f`: every pane |
| `n` | `n` | `notes_toggle` |
| `x` | `x` | `failures_only` in commands and tasks |
| `y` / `Y` | `y` / `Y` | `copy` / `copy_more` |
| `h` | `h` | `files_history` |
| `b` / `B` | `b` / `B` | `mark` / `next_mark`; starred in turns, listed in notes |
| `d` | `d` | `toggle_done` in to-dos and tasks |
| `s` | `o` | `todo_sort`; `s` is the sessions screen (Decisions log) |
| `ctrl+n` | `Ctrl+n` | `new_entry` in notes |
| `ctrl+p` | `Ctrl+p` | `pane_menu`: add, change to, move, close, zoom, save/load/reset layout, keys; also a right-click on a pane's title (for that pane) |
| `ctrl+w` | `Ctrl+w` | `close_pane`; the last pane stays (nothing to quit) |
| `ctrl+alt+arrows` | `Ctrl+Alt+arrows` | `resize_*`: the focused pane grows (right, down) or shrinks (left, up) by 5 %; fixed keys (additions.md 9.3) |
| `space`, `r` | not yet | the games, phase 5 |
| `e` | `e` | the export screen: format, redaction, download |
| `c` | none | clearing the view has no counterpart: panes keep a bounded history and follow on their own |
| `q` | none | the desktop app quits from its tray menu (step 4.1); a browser tab is closed |
| `ctrl+k` | `,` | the keys editor is in the settings screen; "default" resets one key, "all to defaults" all |

## Not yet measured

The second half of step 3.7, ten minutes of the `twelve` layout on a live Claude Code session
with `make measure`, needs the owner's session (it reads real logs). The step stays open.
