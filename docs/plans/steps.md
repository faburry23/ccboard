# Open steps

> **Live plan.** The steps of the old PLAN.md section 14 not yet done, verbatim with their
> **Do**, **Test** and **Done when**. Status lives only in [TODO.md](../../TODO.md). The steps
> done are in [docs/archive/phases.md](../archive/phases.md). When a step is done: delete it
> here, add a line to the archive's record, tick nothing (TODO.md loses the line).

### Phase 3 — the board

- **3.7 Parity check and first measurement** (S)
  **Do:** go through `ref:README.md` "Single views" and "Keys" tables; every row has a
  pane or a key, or a Decisions-log line saying why not. Run the `twelve` layout in
  Chrome on a live session for 10 minutes with `make measure`.
  **Done when:** `docs/MEASURE.md` has the numbers and they meet section 15, or the
  step stays open.

### Phase 4 — the desktop app

- **4.3 Web panes** (M; **spike first**, 2 hours: "Can a child webview be placed
  over a leaf's rectangle and follow resizes on macOS with Tauri 2's `unstable`
  feature?")
  **Do:** on yes, the web pane is a child webview shown and hidden with its leaf. On
  no, an always-on-top window the pane opens and closes; Decisions-log line. URL
  field, back, reload, open in system browser.
  **Turned off by the owner 2026-12-08** (TODO, "Deferred by the owner"): open again only
  if `PAGE_PANE` is turned back on.
  **Done when:** a YouTube page plays (an embed address opens as its watch page, review B.15d); hiding the pane frees its memory (check in
  Activity Monitor and note the numbers).
- **4.4 Release build and updater** (M)
  **Do:** `release.yml` builds the `.dmg` on a tag. The owner provides release
  secrets later; until then the build is unsigned and the README says how to open it
  the first time. Updater configured against GitHub releases.
  **Done when:** a tag builds a `.dmg` that opens on the owner's Mac.
- **4.5 All-day measurement** (S)
  **Do:** eight hours open on the owner's side monitor on a working day, `make measure`
  sampling every 30 s.
  **Done when:** numbers in `docs/MEASURE.md` meet section 15 and memory grew less
  than 20 % over the day. If it grew more, find the leak before ticking.

### Phase 5 — active panes

- **5.1 Games** (M)
  **Do:** `panes/games/runner` (port of `ref:src/ccview/ui/play.py`: space jumps,
  obstacles, score, pause with the state message when Claude stops working, any key
  resumes, high score through `settings`), then `panes/games/snake`. Canvas,
  `requestAnimationFrame`, keyboard and touch.
  **Test:** the loop stops when `visible` is false (reuse 3.3's test); high score
  persists.
  **Done when:** 60 fps on the owner's Mac; keys never leave the pane.
### Phase 7 — other devices and other systems

- **7.1 Browser on another device** (M)
  **Do:** `ccboard serve --tailscale` (2.3) end to end; a web app manifest and icons so
  the page can be added to a phone or tablet home screen; touch: tap selects, tap on a
  tile zooms, swipe from the left edge goes back, long-press copies. Note in README:
  some browsers deliver notifications only to an installed page over HTTPS.
  **Done when:** the board works on a phone and a tablet over the owner's tailnet, and
  the login gate refuses another login with 403.
- **7.2 Linux** (M)
  **Do:** AppImage and `.deb` from CI; tray via libayatana; fix WebKitGTK quirks
  (fonts, scrollbars); document that video in web panes depends on the system's
  codecs.
  **Done when:** the board works on a live session in an Ubuntu VM; screenshot in `docs/`.
- **7.3 Windows** (M)
  **Do:** `.msi` from CI; WebView2 bootstrapper; paths under `%APPDATA%`;
  `CLAUDE_CONFIG_DIR` honoured; `sysinfo` for `ps`.
  **Done when:** core tests pass on Windows in CI; a manual run on a Windows machine or
  VM is noted in the commit.

### Phase 8 — user panes and the SDK

- **8.2 The SDK and the dev loop** (M)
  **Do:** `sdk/pane-sdk/`: an npm package `@ccboard/pane-sdk` with the TypeScript types
  of 9.2 and Appendix A, a `connect()` that performs the bridge handshake and returns
  typed `props` as a subscribable object, `onSlice(name, cb)`, `onEvents(cb)`,
  `query()`, `settings`, and a `render(tile, full)` helper for plain DOM or React. A
  `ccboard pane dev <folder>` command serves the folder with hot reload and opens the
  board with that pane in a `one` layout. `docs/USER_PANES.md`: a tutorial that builds
  the letter counter in under one hundred lines, plus the API reference.
  **Test:** the SDK's own tests against a fake bridge; the tutorial's code compiles and
  runs in the test.
  **Done when:** the owner builds a pane from the tutorial without reading the app's
  code.
### Phase 9 — the owner's features (added 2026-11-30)

**Deferred by the owner (2026-11-30; cost is not a constraint on the owner's plan):**
budget alerts (a daily and weekly USD limit with one notification), a compaction warning
at 85 % of the context, and turn-cost outliers in the turns and recap panes. Written up as
steps 9.10 to 9.12 on 2026-12-02 at the owner's request; **still deferred**: build them
only when the owner schedules them (TODO.md), in any order, each on its own.

- **9.10 Budget alerts** (S; one commit per lettered part; written 2026-12-02,
  deferred) Claude Code's cost is per session; nothing adds up a day or a week. Two
  limits in US dollars, each off by default, each with one notification when passed. The
  money is an estimate: Claude Code's own saved totals plus ccboard's estimate since
  (the `cost` slice's `since_saved`), as the cost pane already shows with "≈". Nothing
  new is read: the turns already carry `cost_usd` and the index already has `turns.cost`.
  **9.10a The spend.** `store::search::spend(conn, from, to) -> f64`: the sum of
  `turns.cost` for the turns whose `started` falls in `[from, to)` (seconds since 1970),
  across every indexed session; a turn without a cost counts 0. `local_day_start(now,
  offset)` and `local_week_start(now, offset)` (Monday 00:00 local, the day view's offset,
  `chrono` as 9.3c uses it; both take `now` and the offset as parameters, never the
  clock). The live session's turns are in the index while recording is on (the recorder
  indexes as it goes); with recording off there is no spend to add up and the alerts say
  so (9.10c). **Test:** `tests/store.rs`: three sessions, turns on Sunday 23:30, Monday
  00:10 and Tuesday local time at a fixed offset: `spend` for Monday is the Monday turn
  only, for the week Monday 00:00 → now both of the week's turns; a turn with no cost
  adds 0; the week starts on Monday at both a positive and a negative offset.
  **9.10b The notification.** Settings `budget.day_usd` and `budget.week_usd` (numbers, 0
  or absent for off; PLAN 12's table gains them). The hub checks on its 5 s status
  heartbeat (as the idle reminder does, 9.2a), at most once a minute: `Notifier::budget(
  spent_day, spent_week, limits, day_key, week_key) -> Option<Notice>`, one notice per
  limit per day or week (`once("budget:day:<local date>")`, `"budget:week:<monday>"`),
  title "Budget passed", body "Today ≈ $12.40 of your $10 limit" or "This week ≈ $61 of
  $50": an amount and a limit, never a prompt or a project. A new kind `Kind::Budget`
  (setting `notify.budget`, on; webhook event `budget`), held during quiet hours like the
  others (9.2d). **Test:** `notify.rs`: under the limit nothing; over it one notice, not
  again the same day; again the next day; the week the same; a limit of 0 never; both
  limits passed at once give two notices. `tests/hub.rs`: an indexed session over a
  day limit of $0.01 gives one `budget` notice through the shell, once.
  **9.10c Settings and the strip.** Settings: "Daily budget (USD, 0: none)" and "Weekly
  budget (USD, 0: none)", with today's and this week's spend under them ("today ≈ $4.20
  · this week ≈ $18.90"), from a new request `spend {}` → `spend {day, week}`
  (PROTOCOL.md, Appendix B). With recording off the two fields are shown disabled with
  "needs Recording on". The cost pane's title row, when a limit is set, shows the day's
  share ("62 % of today"); nothing when none is set. **Test:** `Screens.test.tsx`
  (the fields save; the spend line; disabled with recording off); `cost.test.tsx` (the
  share in the title row only with a limit). **Help (rule 13):** `50-notifications.md`
  "Budget"; `40-screens.md` (settings); `20-panes.md` (cost). **Done when (9.10):** on
  the owner's Mac, a daily limit below today's spend gives one "Budget passed" notice and
  no second one that day; the settings screen shows today's and this week's spend.

- **9.11 Compaction warning** (S; one commit; written 2026-12-02, deferred) The cost
  pane already shows the context's share and "≈ N turns to auto-compact at this rate";
  nobody looks at it in time. Claude Code compacts on its own at about 92 % of the window
  (`AUTOCOMPACT_SHARE`), and a compaction loses detail the user may want to keep (a
  `/compact` with instructions, or a fresh session, are the user's choice). One
  notification when the context first passes a threshold in a session. **Do:** setting
  `notify.compaction_share` (a share, default 0.85; 0 for off). `Notifier::context(share,
  turns_left, session, threshold) -> Option<Notice>`, once per session and per crossing:
  armed again only after the share falls under the threshold minus 0.1 (a compaction or
  `/clear` drops it), so a share that hovers at 85 % does not repeat. Title "Context
  nearly full", body "85 % of the context · ≈ 3 turns to auto-compact": numbers only. The
  hub calls it when the `cost` slice changes (its `context_share` and `turns_to_compact`).
  New `Kind::Compaction` (setting `notify.compaction`, on; webhook event `compaction`),
  quiet hours as the others. The cost pane's context bar gets a tick at the threshold
  next to the 92 % mark, and its "≈ N turns" line turns amber above the threshold.
  **Test:** `notify.rs`: 0.80 nothing; 0.86 one notice; 0.88 nothing more; 0.70 then
  0.86 again one more; threshold 0 never; another session its own. `cost.test.tsx`: the
  second tick and the amber line above the threshold. **Help (rule 13):**
  `50-notifications.md` "Context nearly full"; `20-panes.md` (cost: the second tick).
  **Done when (9.11):** on the owner's Mac, a long session gives one "Context nearly full"
  notice before Claude Code compacts, and none again until after the compaction.

- **9.12 Turn-cost outliers** (S; one commit; written 2026-12-02, deferred) A turn
  that cost five times the usual is worth a look (a runaway loop, a huge file read twice),
  and the turns and recap panes give every turn the same weight. **Do:** a pure
  `lib/outliers.ts` `outliers(costs: (number | null)[], factor = 3, min = 0.25) -> Set<
  number>`: the indexes whose cost is at least `factor` times the median of the session's
  costed turns so far and at least `min` dollars (so cheap sessions never flag); fewer
  than 5 costed turns flag nothing. The turns pane's line ends with "$1.84 ⬆" in the
  warning colour for an outlier (title "about 4× this session's usual turn"); the recap
  card's cost bit turns amber with the same mark; the cost pane's per-turn table marks the
  row. Settings: "Mark costly turns" (`outliers`, on). No notification: this is for
  looking back. **Test:** `outliers.test.ts` (fewer than 5 turns nothing; the median
  rule; the dollar floor; nulls skipped); `turns.test.tsx` and `recap.test.tsx` (the mark
  on a seeded outlier, none when the setting is off). **Help (rule 13):** `20-panes.md`
  (turns, recap, cost: "⬆ a turn that cost far more than the session's usual one").
  **Done when (9.12):** on the owner's archive, a session with a runaway turn shows it
  marked in turns, recap and cost, and a session of even turns shows no mark.

- **9.13 Tester kit** (S; one commit; written and built 2026-12-02, not yet run) A
  tester without Rust needs three things: a way to turn the debug log on without a
  terminal, a way to measure CPU and memory as the owner does (4.5), and a page that says
  how to open an unsigned app and what to send back. **Do:** (1) Help → "Debug log (from
  the next start)", a tick item: ticked, it writes `<app dir>/debug-log.on`; unticked, it
  removes it; `paths::debug_wanted` honours the file next to `CCBOARD_DEBUG=1`, so the
  app and the command start the log at their next start; a notification says so. Help →
  Open debug log's notice names the item instead of the variable. (2) `scripts/tester/`:
  `TESTER.md`; `ccboard-debug.command` (quits ccboard, opens it with `CCBOARD_DEBUG=1` for
  that run, finds the app in /Applications or next to the script); `ccboard-measure.command`
  (asks for the hours, runs the bundled `ccboard measure --find --interval 30 --log` into
  `~/Desktop/ccboard-measure-<date>.csv`). (3) `make tester`: the .app, TESTER.md and the
  scripts zipped as `target/release/ccboard-tester.zip`. **Files:** `crates/core/src/paths.rs`,
  `app/src-tauri/src/menu.rs`, `scripts/tester/*`, `Makefile`, `docs/SECURITY.md`,
  `README.md`. **Test:** `paths::tests::the_flag_file_turns_the_debug_log_on`;
  `menu::tests::the_app_side_items_send_no_hash` (the new id). **Help (rule 13):**
  `90-troubleshooting.md` "The debug log" and "Testing ccboard for someone else";
  `40-screens.md` the Help menu's items. **Done when:** on the owner's Mac, Help → Debug
  log ticks, a restart writes `debug.log` (since note 20: this run's file in `debug-logs`;
  checked by the owner 2026-12-09) and Help → Open debug log opens it; `make tester`
  gives a zip; on a Mac without Rust the two scripts run from the unzipped folder and the
  CSV has rows for `ccboard-app` and `claude`.

**Later, not in this plan:** a `ccboard mcp` command exposing `query_readonly` and
`search` to an MCP client, so Claude itself can ask about past sessions with targeted
queries. Read-only and opt-in, like `--carry-over`, because results enter Claude's
context.
