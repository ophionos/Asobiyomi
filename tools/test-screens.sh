#!/usr/bin/env bash
# Walks through the app's screens on virtual screens, with an invented extension store and invented sites: no network.
# Usage: tools/test-screens.sh [script...]    (scripts: tests/screens/*.txt. Needs fixtures and tools/build-desktop.sh.)
# The pictures are in build/screens, what each script left in build/screens/data. DARK=1 uses the dark look.
#
# Scripts run side by side, JOBS at once (two for each processor: they wait more than they work). Each has a screen and data of its
# own. One that says "# after X" starts when X has ended, with a copy of what X left. If X isn't among the scripts, that is what X left
# the last time.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="$PWD/build/screens"

# One script. This file calls itself for it, inside its own virtual screen.
if [ -n "${ASOBI_XVFB:-}" ]; then
    script="$1" name="$(basename "$1" .txt)"
    export ASOBIYOMI_DIR="$OUT/data/$name"
    [ -z "${DARK:-}" ] || export BOREALIS_THEME=DARK
    source tools/script-wishes.sh
    LOG="$ASOBIYOMI_DIR/log.txt"
    tools/prepare-script.sh "$script" "$ASOBIYOMI_DIR"
    rm -f "$LOG" "$OUT/$name"-*.png
    (cd build/desktop && exec timeout 300 ./asobiyomi) > "$OUT/$name.out" 2>&1 &
    app=$!
    taken=0 pictures=0
    while kill -0 $app 2>/dev/null; do
        if grant_wish "$LOG" $((taken + 1)) "$OUT/$name-"; then taken=$((taken + 1)); fi
        sleep 0.1
    done
    wait $app || { echo "WRONG $name: the app ended with an error"; tail -30 "$LOG"; exit 1; }
    grep -q '^script finished' "$LOG" && ! grep -E 'PANIC|FAILED|borealis: ' "$LOG" | grep -v 'nhibitor\|gamepad db' || { echo "WRONG $name"; tail -40 "$LOG"; exit 1; }
    never="$(sed -n 's/^# not in the log: //p' "$script")"
    if [ -n "$never" ] && grep -F "$never" "$LOG"; then echo "WRONG $name: the log has something that must not be in it"; exit 1; fi
    echo "ok    $name: $pictures pictures, $SECONDS s"
    exit
fi

[ $# -gt 0 ] || set -- tests/screens/*.txt
source tools/compiler-cache.sh
mkdir -p "$OUT/data"
cargo build -q --release --locked -p asobi-core --example make-test-store --example fill-library
[ -d "$OUT/store" ] || cargo run -q --release --locked -p asobi-core --example make-test-store -- fixtures "$OUT/store"

state="$(mktemp -d)"
trap 'rm -rf "$state"' EXIT
# As many lines in the pipe as scripts may run at once: each takes one, and puts it back.
mkfifo "$state/places"
exec 9<> "$state/places"
for _ in $(seq "${JOBS:-$(($(nproc) * 2))}"); do echo >&9; done

run() {
    local script="$1" name before data
    name="$(basename "$script" .txt)" data="$OUT/data/$(basename "$script" .txt)"
    before="$(sed -nE 's/^# after ([^ :]+).*/\1/p' "$script" | head -1)"
    if [ -n "$before" ]; then
        if [ -e "$state/$before.asked" ]; then
            until [ -e "$state/$before.ended" ]; do sleep 0.1; done
            [ "$(cat "$state/$before.ended")" = 0 ] || { echo "WRONG $name: not run, because $before failed"; return 1; }
        fi
        [ -d "$OUT/data/$before" ] || { echo "WRONG $name: run $before first"; return 1; }
    fi
    read -r -u 9
    rm -rf "$data"
    if [ -n "$before" ]; then cp -r "$OUT/data/$before" "$data"; else mkdir "$data"; cp -r "$OUT/store" "$data/test-sites"; fi
    local result=0
    ASOBI_XVFB=1 dbus-run-session -- xvfb-run -a -n "$2" -s "-screen 0 1280x720x24" tools/test-screens.sh "$script" > "$state/$name.said" 2>&1 || result=1
    echo >&9
    cat "$state/$name.said"
    return $result
}

for script in "$@"; do touch "$state/$(basename "$script" .txt).asked"; done
number=100 all=()
for script in "$@"; do
    # Far apart, so that two of them never try the same screen.
    number=$((number + 20))
    { result=0; run "$script" $number || result=1; echo $result > "$state/$(basename "$script" .txt).ended"; exit $result; } &
    all+=($!)
done
failed=0
for one in "${all[@]}"; do wait "$one" || failed=1; done
exit $failed
