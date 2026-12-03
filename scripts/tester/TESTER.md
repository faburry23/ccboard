# Testing ccboard

Thank you for trying it. ccboard watches the Claude Code sessions on your Mac and shows
them on a board. It only reads the logs Claude Code already writes; it never sends anything
to Claude, never runs it, and never reads your credentials. `docs/SECURITY.md` in the
project lists everything it reads and writes.

This is an unsigned build, so macOS will object once. Four steps.

## 1. Open the app

1. Drag `ccboard.app` from this folder to `/Applications`.
2. Right-click it, choose **Open**, then **Open** again in the dialog. If macOS only offers
   "Move to Trash": open **System Settings → Privacy & Security**, scroll down, and press
   **Open Anyway** next to the ccboard line, then open the app again.
3. If the app later says a command inside it "cannot be opened because the developer
   cannot be verified", run this once in Terminal and try again:
   ```
   xattr -dr com.apple.quarantine /Applications/ccboard.app
   ```
4. The two `.command` scripts in this folder are downloaded files too: open each the
   first time with right-click → **Open**, then **Open** in the dialog.

ccboard lives in the menu bar (the small icon at the top right). Closing its window keeps
it running there; the icon brings the window back. Quit from its menu.

## 2. Install the hook (optional, recommended)

**Help → Install hook…** in the app's menu. Do this from the copy in `/Applications`
(step 1): a copy opened from this folder runs from a temporary place macOS removes later,
so the app refuses and asks you to move it first. It shows the one change it wants to make to
Claude Code's `~/.claude/settings.json` and asks first. With the hook, ccboard knows at
once which session is live when you start `claude`. Without it, it follows the most
recently written log, which also works, a second or two later. **Help → Remove hook…**
takes it out again.

## 3. Use it as you normally use Claude Code

Start `claude` in a project. The strip at the top says whether Claude is working or waiting
for you; the panes fill. Things to try: `Ctrl+p` (pane menu: add, change and move panes,
layouts), `z` (zoom a pane), `/` (filter a pane; `Ctrl+g` steps through the matches),
`?` (help), `,` (settings), `s` (past sessions), `e` (export). A couple of hours of
ordinary work tells more than an hour of poking, but please poke too.

## 4. When something goes wrong (or just looks wrong)

Send a short note of what you did, what you expected and what happened, with:

- **A screenshot**, when it is something you can see.
- **The debug log.** Turn it on with **Help → Debug log (from the next start)**, quit
  ccboard and open it again, make the problem happen again, then **Help → Open debug log**
  and send that file. (Or double-click `ccboard-debug.command` in this folder: it opens
  the app with the log on for that run.) The log holds ids, file paths, counts and error
  messages, never what you or Claude wrote.
- **For slowness, heat or memory**: double-click `ccboard-measure.command`, type how many
  hours (an afternoon is ideal), and work as usual. It writes a CSV on your Desktop with
  the CPU and memory of ccboard and Claude Code every 30 seconds, numbers only. Send the
  CSV, and if you can, Activity Monitor's memory figure for `ccboard` at the end.
- **Which session**: the project folder and roughly when, so the right log can be looked
  at on your side if needed. An export (`e` in the app) holds the session's content; send
  one only if you are comfortable with that, with **redact** ticked.

A freeze, a pane that stays empty while Claude works, a wrong state in the strip, a
notification that did not arrive, a key that did nothing: all worth a line. So is anything
you expected to find and did not.
