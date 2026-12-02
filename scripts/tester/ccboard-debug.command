#!/bin/bash
# ccboard tester kit (TESTER.md): opens ccboard with the debug log on, for this run only.
# Double-click it. The log is ~/Library/Application Support/ccboard/debug.log
# (Help → Open debug log in the app). It holds ids, paths, counts and errors, never your
# session's content.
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
# one ccboard at a time: a second start hands over to the running one, which has no log
osascript -e 'tell application "ccboard" to quit' >/dev/null 2>&1
sleep 1
echo "Opening $APP with the debug log on."
echo "When the problem has happened: Help → Open debug log, and send that file."
CCBOARD_DEBUG=1 "$APP/Contents/MacOS/$EXE" >/dev/null 2>&1 &
disown
sleep 2
echo "You can close this window."
