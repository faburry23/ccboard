# The panes

One section per pane, in the order the pane menu adds them. Keys listed here work while
the pane has the focus. Every pane also takes the board's keys ([keys](30-keys.md)).
The filter ({key:filter}) keeps the entries with the text and marks every place it is
drawn. In commands, diffs, messages, errors and turns its box counts the matches and steps
through them; in tasks, to-dos, files, recap, web and tests it counts them. Timeline and
history have no filter ([find in a pane](10-start.md#find-in-a-pane)).

## Commands (`commands`)

Every command Claude ran, with the first lines of the command and the last lines of the
output (all of a short one), its status (✓, ✗, ~ for a harmless non-zero exit), its duration and a mark when it
was risky (⚠ caution, ☠ danger), and ↻ on the call that closed a loop (see errors). Other tools are one line each. A rule per turn shows the
prompt; a click on it selects the turn, and while a long turn scrolls by its rule stays
at the top of the pane. {key:expand} opens an entry (the full output of an old one is read
from the log), {key:failures_only} shows failures only. Progress notes are in the messages pane, not here.

## Questions (`questions`)

What Claude is waiting on you for: an open question with its options, the permission
prompt and what it asks for, and your last answers.

## Diffs (`diffs`)

Every file change as a diff, coloured by line, with a mark when you edited the change
yourself before accepting it. {key:expand} opens or closes a change; {key:open_editor}
opens the file in your editor at the first changed line. {key:diff_side} shows the changes
side by side (old on the left, new on the right) and back; the pane keeps the choice with
the layout, and its title says "side by side".

## Turns (`turns`)

One line per turn: the prompt, the time, how many commands and files. Bookmarked turns
have a star. A click selects the turn everywhere.

## To-dos (`todos`)

Claude's to-do list as it keeps it. {key:toggle_done} shows finished items,
{key:todo_sort} sorts by priority or by number.

## Recap (`recap`)

One card per turn: time, commands, files changed, tests, cost and anything flagged.

## Errors (`errors`)

Everything that needed you: failed commands, denied ones, tool errors, API errors
(Claude's request failed: a login that expired, an overloaded server), interruptions,
compactions (the conversation was summarized to make room), findings (a dangerous
command, a secret in the output, a claim of success with nothing to show for it, a loop)
and, when the log has lines ccboard does not understand, one "log format" entry. Your
own risk rules live in `rules.toml` in the data folder (Help → Open data folder), one
`[[rule]]` each: a `name`, a `level` (`danger`, the default, or `caution`), an optional
`reason`, and either a `pattern` (a regular expression on the command) or a `command`
with `flags` (every one present, as in `command = "npm"`, `flags = ["publish"]`). They
are read again when the file changes. When it has a mistake, a "⚠ your rules" line at
the top says what: your rules are off until it is fixed, the built-in ones still run. Grouped by kind, the worst first (danger, secrets, failures, denials…), each line
with its turn. {key:ack} clears what is on screen: the pane empties, and from then on
anything it shows is new, so a glance at a second monitor means something. {key:toggle_done}
shows the cleared entries again; the title counts only the new ones. A **loop** (↻, amber) is Claude going round in circles within a turn: the same
command failing three times in a row, one file edited five times without running
anything, or the same tests run four times without passing once. It never notifies.

## Tests (`tests`)

Test runs found in the commands: passed and failed counts per run and the names of the
failing tests.

## Cost (`cost`)

What `/cost` shows, live: total cost, tokens per model, the context's use with a forecast,
API and wall time, lines added and removed.

## Web (`web`)

Every web fetch and search Claude made, with its address.

## Tasks (`tasks`)

Background commands, monitors and agents, with their status. Open one to see its last lines of
output while it runs. {key:toggle_done} shows finished ones, {key:failures_only} failed
ones only. {key:ack} clears the finished and failed tasks on screen (running ones stay);
the title counts the running tasks and the failures you have not cleared.

## Git (`git`)

The branch, the uncommitted files (those Claude changed are marked) and the commits made
during this session. Read-only: ccboard never runs a git command that changes anything.

## Timeline (`timeline`)

One bar per turn: thinking, time in tools by kind, and the time Claude waited for you.

## Context (`context`)

The model, the mode, the MCP servers, the skills used and the memory files loaded.

## System (`system`)

CPU and memory of the whole machine, and Claude Code's own processes: their CPU as a share
of the whole machine too (the same unit as the gauge above), and their memory.

## Notes (`notes`)

Your notes for the session, kept with it. {key:new_entry} starts a new timestamped entry.
Bookmarks are listed here too.

## Files (`files`)

The project's files, marked with what Claude read and changed. Select one to read it.
{key:files_touched} shows touched files only, {key:files_view} switches between the file
and its changes, {key:files_history} lists its versions in this session. {key:open_editor}
opens the file in your editor ([open in editor](40-screens.md#open-in-editor)).

## History (`history`)

The earlier sessions that changed the file selected in the files pane. A row shows that
change's diff.

## Messages (`messages`)

Your prompts and Claude's answers, as Markdown. {key:notes_toggle} shows Claude's progress
notes between the answers. A long session opens on its newest part ("older entries not
shown"); {key:prev_turn} and {key:next_turn}, or a click in the turns pane, bring an older
turn back.

## Web page (`page`)

A web page inside the board, for documentation or a video. Type an address in the pane's
bar and press Enter; ✕ closes the page, the ⤢ button zooms the pane. In the desktop app a
click inside the page sends your keys to the page: use the pane's bar or its title to
come back to the board. A video costs what a browser tab costs; the page is unloaded
whenever the pane is hidden. A YouTube embed address opens as its watch page.

## Runner (`runner`)

A small game for while Claude works. It runs only while the pane is focused or zoomed, and
stops when Claude needs you.

## Snake (`snake`)

The same, as a snake.

## Plot (`plot`)

One series per turn, as a chart: tokens, cost, duration or context use.

## Approvals (`approvals`)

The commands you approved by hand in the last 30 days, most often first, each with the
allow rule to paste into Claude Code's `settings.json` so it stops asking
(`Bash(npm test:*)`). {key:copy} copies the selected rule, {key:copy_more} every rule as a
ready `"permissions"` block. Only sessions ccboard was watching are counted, and only
while recording is on.

## Agents (`agents`)

The subagents Claude started (its Agent and Task tools): what each was asked, whether it is
running, done or failed, how long it took, and the first and last lines of what it
reported; {key:expand} shows the rest. A click selects the call in every pane. The counter
says how many are running and done. An agent Claude started in the background stays
running until Claude Code says it finished or failed, and also shows in the Tasks pane.
Claude Code's log has no per-agent cost or commands;
when its subagent lines do appear, each agent says how many calls ran inside it.
