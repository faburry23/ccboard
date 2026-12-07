# ccboard

A desktop monitor for Claude Code sessions. Many live panes at once, like a control
room: commands, file changes, messages, to-dos, tests, cost, questions and findings,
with a state strip that says from across the room whether Claude is working or
waiting for you. It reads the session log Claude Code already writes and never sends
anything back. Built with Rust and Tauri; the same board also opens in a browser tab.

Status: in development, macOS first. There is no installer yet: build it from source.

## Getting started

You need Rust (stable), Node 22 with pnpm 9, and on macOS the Xcode command line tools.

1. **Build the board, then the command** (the command carries the board inside it, so
   build the board first), and put the command on your path:
   ```
   pnpm -C app install && pnpm -C app build
   cargo install --path crates/cli
   ```
2. **Install the hook** so ccboard knows at once which session is live (it shows the
   change to `~/.claude/settings.json` and asks before writing it):
   ```
   ccboard init
   ```
3. **Open the board**, one of:
   - the desktop app: `make build`, then open `target/release/bundle/macos/ccboard.app`
     (or, once one is published, a package from the [releases](https://github.com/faburry23/ccboard/releases):
     `.dmg`, `.AppImage`, `.deb`, `.msi`; see "Opening a downloaded build" below).
     It lives in the menu bar, follows the newest Claude Code session (by its hook's
     pointer, else its log; a session started later takes over), and notifies you when Claude needs approval, asks a question, finishes, or does
     something dangerous;
   - a browser tab: `ccboard serve` in your project folder, then open the address it
     prints. It follows that folder's session.
4. Start `claude` in a project. Within a second the strip shows its state and the panes
   fill.

On the board: `Ctrl+p` opens the pane menu (add, change, move, close panes; layouts), `z`
zooms the focused pane, `,` opens the settings (keys included), `s` the archived sessions,
`e` export.

## Opening a downloaded build

The release builds are not signed yet, so each system objects once:

- **macOS**: drag `ccboard.app` to `/Applications`, right-click it, **Open**, then **Open**
  in the dialog. If macOS only offers "Move to Trash": **System Settings → Privacy &
  Security**, scroll down, **Open Anyway**, then open the app again. If the app later says
  the command inside it "cannot be opened because the developer cannot be verified":
  `xattr -dr com.apple.quarantine /Applications/ccboard.app`, once.
- **Linux**: `chmod +x ccboard_*.AppImage` and run it, or `sudo apt install ./ccboard_*.deb`.
  It needs WebKitGTK 4.1 and libayatana-appindicator, which the `.deb` pulls in.
- **Windows**: SmartScreen says the publisher is unknown: **More info → Run anyway**. The
  installer fetches WebView2 when the machine does not have it.

## More

- `ccboard --help` lists every command: status, search (`grep`), statistics, export,
  read-only SQL (`query`), cleaning the archive, your own panes (`panes`).
- [docs/SECURITY.md](docs/SECURITY.md): everything ccboard reads, writes, deletes and
  listens on, and what it never does. `ccboard audit` prints it with your real paths.
- [docs/USER_PANES.md](docs/USER_PANES.md): write your own pane.
- Something wrong? In the app, Help → Debug log (from the next start), quit and open it
  again, then Help → Open debug log. From a terminal, start ccboard with `CCBOARD_DEBUG=1`
  in the environment; the file is `debug.log` in its data folder
  (`~/Library/Application Support/ccboard` on macOS). It holds ids, paths and errors,
  never your session's content.
- Giving it to someone to test? `make tester` makes a zip with the app, the steps
  (TESTER.md) and two scripts: the app with the debug log on, and CPU and memory samples
  to a CSV.
