# Budgets and measurements

The numbers ccboard must stay within, and what was measured. A step that asks for a
measurement is not done until its numbers are here and meet the budget.

## Budgets

Measured on the owner's Mac (Apple silicon), averaged over 60 s unless stated.

| What | Budget |
|---|---|
| One follower on a quiet log (CLI) | 0.0 % CPU, under 30 MB RSS |
| Desktop app, `twelve` layout, Claude idle | under 0.5 % CPU, under 150 MB RSS (all of the app's processes) |
| Desktop app, Claude working | under 5 % CPU |
| Replay of a 220 MB / 30k-line log | first frame under 3 s, complete under 5 s |
| Launch to first frame | under 0.5 s warm, 1.5 s cold |
| Eight-hour run | RSS growth under 20 % |
| Installer size, macOS | under 20 MB |
| Search over 100 sessions | under 100 ms |

## How to measure

`make measure` runs `ccboard measure [--seconds N] [--find]`. It samples every process
whose command line contains `ccboard`, plus `claude`, once per second, and prints the
average and peak CPU and RSS per process. For the webview helper processes, also note
Activity Monitor's numbers.

Write each result below with the date, the commit, the machine, the layout, and what
Claude was doing.

## Results

### 2026-11-28 · step 1.5 · on top of 7fcbf03 · Apple M1, macOS 27.0.1

| What | Measured | Budget |
|---|---|---|
| Replay of a 228 MB / 30,000-line log (generated from fixture shapes; release build) | first batch 0.11 s, complete 0.37 s | complete under 2 s (step 1.5) |
| One follower on a quiet log (`ccboard follow`, release), 60 s, one sample per second | 0.0 % avg CPU (0.1 % peak), 8.3 MB RSS | 0.0 % CPU, under 30 MB RSS |

How: `cargo test --release -p ccboard-core --test replay_speed -- --ignored --nocapture`;
`ccboard follow --session <copy of mixed.jsonl>` with `CLAUDE_CONFIG_DIR` and `CCBOARD_DIR`
pointing at empty folders, then `make measure MEASURE_ARGS="<pid> --seconds 60"`. Claude was
not involved.

### 2026-11-28 · steps 1.6, 1.8, 1.10 · Apple M1, macOS 27.0.1

(Recorded by those steps; moved here from the budgets table, where they had been pasted.)

| What | Measured | Budget |
|---|---|---|
| Same replay with the derived state (step 1.6, on top of 86f8c56) | first batch 0.15 s, complete 0.53 s | complete under 2 s |
| Search over 100 archived fixture sessions (step 1.8, `store::search`, debug build) | 2.9 ms (0.6 ms release) | under 100 ms |
| `ccboard hook` (release), 30 runs each, SessionStart and Stop | median 5.8 ms and 5.5 ms; the very first run of a new binary 242 ms (macOS checks it once) | under 50 ms |

### 2026-11-28 · audit after 3.4 · on top of 28ad5cb · Apple M1, macOS 27.0.1

| What | Measured | Budget |
|---|---|---|
| Replay of the 228 MB / 30,000-line log (release), before the fix | first batch 0.80 s, complete 2.57–2.66 s (3 runs) | complete under 2 s (step 1.5) |
| Same at 515ea62 (1.6) and 5d0861e (1.7) | 0.84 s and 2.66 s: the watchers of 1.7 made it slower | |
| Same after the fix (secret rules: literal prefilters, byte token scan) | first batch 0.50 s, complete 1.66–1.72 s (3 runs) | complete under 2 s |

How: `cargo test --release -p ccboard-core --test replay_speed -- --ignored --nocapture`. The
machine was also busy (load average about 3.8), so these are slower than the 1.5/1.6 rows.

### 2026-11-28 · step 3.7 · on top of 4707340 · the owner's Mac (Apple silicon)

`make measure MEASURE_ARGS="--find --seconds 600"`, 600 s, one sample a second, the `twelve`
layout open in Chrome on a live Claude Code session while Claude worked (run by the owner).

| Process | avg CPU % | max CPU % | avg RSS MB | max RSS MB |
|---|---|---|---|---|
| `ccboard serve` (the board's server) | 0.2 | 2.0 | 14.8 | 19.9 |
| `claude` | 8.4 | 49.9 | 347.3 | 479.4 |

A second `ccboard serve` (an old one left running, 0.0 % and 1.9 MB) and the measuring process
(0.0 %) are left out. Not in this table: the Chrome tab's own CPU while Claude worked, which
`make measure` does not sample (section 15: note the browser's numbers by hand). Idle, the tab
used 0 % CPU and 59 MB (step 3.2).
