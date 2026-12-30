#!/usr/bin/env bash
# Walks through the app's screens on a virtual screen, with an invented extension store and invented sites: no network.
# Usage: tools/test-screens.sh [script...]    (scripts: tests/screens/*.txt. Needs fixtures and tools/build-desktop.sh.)
# The pictures are in build/screens. DARK=1 uses the dark look.
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || set -- tests/screens/*.txt
OUT="$PWD/build/screens"
mkdir -p "$OUT"
if [ -z "${ASOBI_XVFB:-}" ]; then
    [ -d "$OUT/store" ] || cargo run -q --release -p asobi-core --example make-test-store -- fixtures "$OUT/store"
    ASOBI_XVFB=1 exec dbus-run-session -- xvfb-run -a -s "-screen 0 1280x720x24" "$PWD/tools/test-screens.sh" "$@"
fi
export ASOBIYOMI_DIR="$OUT/data"
[ -z "${DARK:-}" ] || export BOREALIS_THEME=DARK
LOG="$ASOBIYOMI_DIR/log.txt"
for script in "$@"; do
    name="$(basename "$script" .txt)"
    # A script whose first line is "# after X" goes on where X stopped.
    grep -q '^# after ' "$script" || { rm -rf "$ASOBIYOMI_DIR"; mkdir -p "$ASOBIYOMI_DIR"; cp -r "$OUT/store" "$ASOBIYOMI_DIR/test-sites"; }
    cp "$script" "$ASOBIYOMI_DIR/script"
    rm -f "$LOG" "$OUT/$name"-*.png
    (cd build/desktop && exec timeout 300 ./asobiyomi) > "$OUT/$name.out" 2>&1 &
    app=$!
    taken=0
    while kill -0 $app 2>/dev/null; do
        wanted="$(grep '^picture ' "$LOG" 2>/dev/null | sed -n "$((taken + 1))p" | cut -d' ' -f2 || true)"
        if [ -n "$wanted" ]; then
            sleep 0.7
            taken=$((taken + 1))
            import -window root "$OUT/$name-$(printf %02d $taken)-$wanted.png" || true
        fi
        sleep 0.1
    done
    wait $app || { echo "WRONG $name: the app ended with an error"; tail -30 "$LOG"; exit 1; }
    grep -q '^script finished' "$LOG" && ! grep -E 'PANIC|FAILED|borealis: ' "$LOG" | grep -v 'inhibitor service\|gamepad db' || { echo "WRONG $name"; tail -40 "$LOG"; exit 1; }
    echo "ok    $name: $taken pictures"
done
