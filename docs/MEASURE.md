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

None yet.
