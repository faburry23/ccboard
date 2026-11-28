# Budgets and measurements

The numbers ccboard must stay within, and what was measured. A step that asks for a
measurement is not done until its numbers are here and meet the budget.

## Budgets

Measured on the owner's Mac (Apple silicon), averaged over 60 s unless stated.

| What | Budget |
|---|---|
| Same replay with the derived state (step 1.6, on top of 86f8c56) | first batch 0.15 s, complete 0.53 s | complete under 2 s |
| Search over 100 archived fixture sessions (step 1.8, `store::search`, debug build) | 2.9 ms (0.6 ms release) | under 100 ms |
| `ccboard hook` (release), 30 runs each, SessionStart and Stop | median 5.8 ms and 5.5 ms; the very first run of a new binary 242 ms (macOS checks it once) | under 50 ms |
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
