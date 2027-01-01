#!/usr/bin/env bash
# Starts the desktop app (tools/build-desktop.sh) on a virtual screen, looks at its first screen and at the
# diagnostics, closes it with + and Exit, and then starts and quits it 20 times. Needs dbus, xvfb, xdotool, imagemagick and
# tesseract-ocr. The pictures stay in build/desktop/screen*.png.
set -euo pipefail
cd "$(dirname "$0")/../build/desktop"
if [ -z "${ASOBI_XVFB:-}" ]; then
    ASOBI_XVFB=1 exec dbus-run-session -- xvfb-run -a -s "-screen 0 1280x720x24" "$OLDPWD/tools/test-desktop.sh"
fi
export ASOBIYOMI_DIR="$PWD/test-data"
LOG="$ASOBIYOMI_DIR/log.txt"
rm -rf "$ASOBIYOMI_DIR" && mkdir "$ASOBIYOMI_DIR"
fail() { echo "WRONG $1"; echo "===== log"; cat "$LOG" || true; exit 1; }
has() { [ "$(grep -c "$1" "$LOG" 2>/dev/null)" = "$2" ] || fail "'$1' should be in the log $2 times"; }

./asobiyomi > app.txt 2>&1 &
APP=$!
trap 'kill $APP 2>/dev/null || true' EXIT
for _ in $(seq 100); do grep -qs '^interface ready' "$LOG" && break; sleep 0.1; done
has '^ping answered' 1
has '^interface ready' 1
sleep 1
# Takes a picture and looks for a text in it.
shows() {
    import -window root "$1.png"
    # Twice as large and without colour reads best.
    local text="$(convert "$1.png" -colorspace Gray -resize 200% png:- | tesseract - - --psm 11 2>/dev/null | tr -s '\n' ' ')"
    echo "$1.png says: $text"
    case "$text" in *"$2"*) echo "ok    $3" ;; *) fail "'$2' is not on the screen" ;; esac
}
shows screen "Welcome" "the first screen says what to do first"
# Under Settings, Developer, Diagnostics. There are no extensions here, so the test it starts must say so.
xdotool key --delay 200 Down Down Down Down Down Right; sleep 0.5
# Developer is the last section, and Diagnostics its second row.
xdotool key --delay 120 $(printf 'Down %.0s' $(seq 20)) Return; sleep 1.5
xdotool key --delay 200 Down Return; sleep 1.5
xdotool key x; sleep 1.5
shows screen-diagnostics "no extension to test" "the diagnostics screen shows the core's lines"

xdotool key equal; sleep 1.5
shows screen-exit "Exit Asobiyomi?" "+ asks first"
xdotool key Return; sleep 1.5
kill -0 $APP 2>/dev/null || fail "Cancel closed the app"
shows screen-stayed "no extension to test" "Cancel goes back to the same screen"
xdotool key equal; sleep 1.5
has '^question: Exit Asobiyomi?' 2
xdotool key --delay 200 Right Return
for _ in $(seq 100); do kill -0 $APP 2>/dev/null || break; sleep 0.1; done
kill -0 $APP 2>/dev/null && fail "Exit did not close the app"
wait $APP || fail "closing ended with an error"
has '^core stopped' 1
echo "ok    + and Exit close the app cleanly"

echo start > "$ASOBIYOMI_DIR/autorun"
rm "$LOG"
for i in $(seq 20); do timeout 20 ./asobiyomi > app.txt 2>&1 || fail "start $i ended with an error"; done
has '^interface ready' 20
has '^core stopped' 20
echo "ok    20 starts in a row"
! grep -E 'PANIC|FAILED' "$LOG" || fail "a failure in the log"
