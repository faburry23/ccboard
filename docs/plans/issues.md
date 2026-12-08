# Issues

> **Live detail.** Status is in [TODO.md](../../TODO.md) (Known issues); this file keeps what
> was seen, found and fixed. An issue closes only when the owner confirms it gone.

Problems seen while using ccboard, kept here until the owner confirms them gone. A fix
in the code does not close an issue: the owner's check does.

## 1. The app froze while quitting and the Mac froze with it (2026-11-29, ~03:20)

**Seen by the owner.** Closing the desktop app did not work: not with Cmd+Q, not from
the menu bar. Claude Code had been closed first. The whole machine stopped responding
for 30–60 s; after that, Activity Monitor's Force Quit took about 2 minutes. It felt
like a memory leak.

**Found (2026-11-30).** Quitting (Cmd+Q, the app menu, the tray's Quit) runs
`RunEvent::Exit` on the app's main thread, which stopped the built-in server and waited
for its thread. That thread never ended while the board window was still connected:
dropping the server's async runtime waits for every blocking task, and each connected
board has one that waits on the hub for frames to forward, forever. So the main
thread blocked for good in the middle of quitting: a spinning cursor, no Cmd+Q, nothing
in the menu bar. A test reproduces it: `stopping_returns_while_a_board_is_still_connected`
in `crates/serve/tests/server.rs` failed (still waiting after 5 s).

**Fixed in code (not yet confirmed by the owner).**
- The server's runtime is shut down with a 500 ms limit (`crates/serve/src/lib.rs`); the
  test now passes in 0.5 s.
- The app stops the server on another thread and waits at most 2 s
  (`app/src-tauri/src/lib.rs`), so quitting can never hang on it again.

**Not explained yet.** A frozen main thread blocks only that app; it should not freeze
the whole Mac. Two other things ran at the same time:
- Claude was building the app (`pnpm tauri dev`, a full debug build of Tauri) for the
  web page pane test. A build like that uses every core and a lot of memory for
  minutes. On a MacBook Air at 8 % battery it can make everything stall. That build was
  stopped soon after.
- A `ccboard serve` started by an earlier Claude session was still running (pid 7487,
  idle: 0 % CPU, 5 MB). It is not the cause, but it should be quit (`kill 7487`).

No crash or hang report for ccboard was found in `~/Library/Logs/DiagnosticReports`.

**To check (owner).**
1. Build the app again (`make build`), open it, and quit with Cmd+Q while the board is
   showing a live session. It should close within about 2 s.
2. Watch the app's memory in Activity Monitor over a working day (step 4.5). If it
   grows, the leak is real and separate from the hang.
3. If the Mac freezes again, note the time. `log show --last 10m` around it and
   `~/Library/Logs/DiagnosticReports` then say which process held the machine.
