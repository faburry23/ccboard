#!/bin/bash
# ccboard tester kit (TESTER.md): opens ccboard with the debug log on, for this run only.
# Double-click it. The logs are in ~/Library/Application Support/ccboard/debug-logs, one
# file per run (Help → Open debug log in the app). They hold ids, paths, counts and errors,
# never your session's content.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="${CCBOARD_APP:-/Applications/ccboard.app}"
[ -d "$APP" ] || APP="$HERE/ccboard.app"
if [ ! -d "$APP" ]; then
  echo "ccboard.app was not found in /Applications or next to this script."
  read -r -p "Press Enter to close. " _
  exit 1
fi
EXE="$(defaults read "$APP/Contents/Info" CFBundleExecutable 2>/dev/null || echo ccboard-app)"
if [ ! -x "$APP/Contents/MacOS/$EXE" ]; then
  echo "$APP has no program at Contents/MacOS/$EXE."
  read -r -p "Press Enter to close. " _
  exit 1
fi
# one ccboard at a time: a second start hands over to the running one, which has no log.
# Quitting can take a few seconds (the server stops): wait until it is gone, up to 15 s
# (review SYS-12).
osascript -e 'tell application "ccboard" to quit' >/dev/null 2>&1
for _ in $(seq 1 75); do
  pgrep -x "$EXE" >/dev/null || break
  sleep 0.2
done
if pgrep -x "$EXE" >/dev/null; then
  echo "ccboard did not quit. Quit it from its menu bar icon, then open this script again."
  read -r -p "Press Enter to close. " _
  exit 1
fi
echo "Opening $APP with the debug log on."
echo "When the problem has happened: Help → Open debug log, and send that file"
echo "(or run: \"$APP/Contents/MacOS/ccboard\" debug send, and send the zip on your Desktop)."
# through LaunchServices, as a double-click does, with the variable for this run only
open -n --env CCBOARD_DEBUG=1 "$APP"
echo "You can close this window."
