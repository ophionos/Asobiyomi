#!/usr/bin/env bash
# Walks through the app's screens on virtual screens, with an invented extension store and invented sites: no network.
# Usage: tools/test-screens.sh [script...]    (scripts: tests/screens/*.txt. Needs fixtures and tools/build-desktop.sh.)
#        SHARE=1/2 tools/test-screens.sh      one of two halves, SHARE=few the important ones (tools/share-scripts.py)
# The pictures are in build/screens, what each script left in build/screens/data. DARK=1 uses the dark look.
# LONG=1 uses a made-up language with longer texts (tools/make-long-labels.py) and lists the labels that are cut off.
#
# Scripts run side by side, JOBS at once (one more than there are processors: with twice as many, a finger comes too early for a busy
# app). One with "# alone" measures how smooth the app is, so it runs before the others with nothing beside it. Each has a screen and data of its
# own. One that says "# after X" starts when X has ended, with a copy of what X left. If X isn't among the scripts, that is what X left
# the last time. Nearly all go on after 01-first-steps or 02-reading, so what these leave is made without the interface and nobody waits
# for them. They run too, and must leave the same (tools/check-prepared.py).
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="$PWD/build/screens"

# One script. This file calls itself for it, inside its own virtual screen.
if [ -n "${ASOBI_XVFB:-}" ]; then
    script="$1" name="$(basename "$1" .txt)"
    export ASOBIYOMI_DIR="$OUT/data/$name"
    [ -z "${DARK:-}" ] || export BOREALIS_THEME=DARK
    [ -z "${LONG:-}" ] || export BOREALIS_LANG=qps
    source tools/script-wishes.sh
    # The browser of 18b-login and those after it.
    export PATH="$PWD/tests/screens/browser:$PATH"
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

if [ $# = 0 ]; then
    if [ -n "${SHARE:-}" ]; then chosen="$(tools/share-scripts.py "$SHARE")"; else chosen="$(grep -L '^# only in the emulator' tests/screens/*.txt)"; fi
    [ -n "$chosen" ] || { echo "WRONG no scripts for SHARE=$SHARE"; exit 1; }
    set -- $chosen
fi
source tools/compiler-cache.sh
mkdir -p "$OUT/data"
rm -rf build/desktop/resources/i18n/qps
[ -z "${LONG:-}" ] || tools/make-long-labels.py build/desktop/resources/i18n
cargo build -q --release --locked -p asobi-core --example make-test-store --example fill-library --example fall-behind \
    --example make-read-library
[ -d "$OUT/store" ] || cargo run -q --release --locked -p asobi-core --example make-test-store -- fixtures "$OUT/store"
rm -rf "$OUT/prepared"
cargo run -q --release --locked -p asobi-core --example make-read-library -- "$OUT/store" "$OUT/prepared" > "$OUT/prepared.txt" 2>&1 \
    || { cat "$OUT/prepared.txt"; echo "WRONG the prepared library could not be made"; exit 1; }

state="$(mktemp -d)"
trap 'rm -rf "$state"' EXIT
# As many lines in the pipe as scripts may run at once: each takes one, and puts it back.
mkfifo "$state/places"
exec 9<> "$state/places"
for _ in $(seq "${JOBS:-$(($(nproc) + 1))}"); do echo >&9; done

run() {
    local script="$1" name before from data
    name="$(basename "$script" .txt)" data="$OUT/data/$(basename "$script" .txt)"
    before="$(sed -nE 's/^# after ([^ :]+).*/\1/p' "$script" | head -1)"
    from="$OUT/data/$before"
    if [ -d "$OUT/prepared/$before" ] && [ -n "$before" ]; then
        from="$OUT/prepared/$before"
    elif [ -n "$before" ]; then
        if [ -e "$state/$before.asked" ]; then
            until [ -e "$state/$before.ended" ]; do sleep 0.1; done
            [ "$(cat "$state/$before.ended")" = 0 ] || { echo "WRONG $name: not run, because $before failed"; return 1; }
        fi
        [ -d "$from" ] || { echo "WRONG $name: run $before first"; return 1; }
    fi
    read -r -u 9
    rm -rf "$data"
    if [ -n "$before" ]; then cp -r "$from" "$data"; else mkdir "$data"; cp -r "$OUT/store" "$data/test-sites"; fi
    local result=0
    ASOBI_XVFB=1 dbus-run-session -- xvfb-run -a -n "$2" -s "-screen 0 1280x720x24" tools/test-screens.sh "$script" > "$state/$name.said" 2>&1 || result=1
    echo >&9
    if [ $result = 0 ] && [ -d "$OUT/prepared/$name" ] && [ -z "${LONG:-}" ]; then tools/check-prepared.py "$OUT/prepared/$name" "$data" || result=1; fi
    cat "$state/$name.said"
    return $result
}

# Its finger knows only where the English buttons are.
if [ -n "${LONG:-}" ]; then
    for script in "$@"; do shift; [[ "$script" == */10* ]] || set -- "$@" "$script"; done
fi
for script in "$@"; do touch "$state/$(basename "$script" .txt).asked"; done
number=100 all=() failed=0
start() {
    # Far apart, so that two of them never try the same screen.
    number=$((number + 20))
    { result=0; run "$1" $number || result=1; echo $result > "$state/$(basename "$1" .txt).ended"; exit $result; } &
}
for script in "$@"; do
    if grep -q '^# alone' "$script"; then start "$script"; wait $! || failed=1; fi
done
for script in "$@"; do
    if ! grep -q '^# alone' "$script"; then start "$script"; all+=($!); fi
done
for one in "${all[@]}"; do wait "$one" || failed=1; done
[ -z "${LONG:-}" ] || { for script in "$@"; do grep -hoE "cut off in .*" "$OUT/data/$(basename "$script" .txt)/log.txt" || true; done; } | awk -F⟦ '!seen[$2]++'
exit $failed
