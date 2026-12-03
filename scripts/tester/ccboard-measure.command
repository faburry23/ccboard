#!/bin/bash
# ccboard tester kit (TESTER.md): samples the CPU and memory of every ccboard process and
# every running Claude Code session, every 30 seconds, into a CSV on your Desktop. Numbers
# only (time, process id, program name, CPU %, memory), nothing from your sessions.
# Double-click it, type how many hours, leave the window open. Ctrl+C stops it early; the
# CSV keeps what was sampled.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="${CCBOARD_APP:-/Applications/ccboard.app}"
[ -d "$APP" ] || APP="$HERE/ccboard.app"
CLI="$APP/Contents/MacOS/ccboard"
if [ ! -x "$CLI" ]; then
  echo "The ccboard command was not found inside $APP (is the app in /Applications or next to this script?)."
  read -r -p "Press Enter to close. " _
  exit 1
fi
read -r -p "How many hours? [1] " HOURS
HOURS="${HOURS:-1}"
SECS="$(awk -v h="$HOURS" 'BEGIN { printf "%d", h * 3600 }')"
if [ "$SECS" -lt 60 ]; then
  echo "That is not a number of hours I understand: $HOURS"
  read -r -p "Press Enter to close. " _
  exit 1
fi
OUT="$HOME/Desktop/ccboard-measure-$(date +%Y%m%d-%H%M).csv"
echo "Sampling for $HOURS hour(s), every 30 s, into $OUT"
echo "Keep ccboard and Claude Code running as you normally would. Leave this window open."
# Ctrl+C ends the sampling, not this window: the closing lines still show (review SYS-14)
trap 'echo; echo "Stopped early. Send $OUT"; read -r -p "Press Enter to close. " _; exit 0' INT
"$CLI" measure --find --seconds "$SECS" --interval 30 --log "$OUT"
echo
echo "Done. Send $OUT"
read -r -p "Press Enter to close. " _
