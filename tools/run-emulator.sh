#!/usr/bin/env bash
# Runs the app in the Ryubing emulator on a virtual screen, without firmware or keys, and checks what it did.
# Usage: tools/run-emulator.sh app.nro [app.elf]    (Linux x64. Needs xvfb, xdotool, imagemagick, tesseract-ocr,
#                                                   python3-pil and a software Vulkan driver.)
#
# EMULATOR_RUN=tests   (the default) opens the diagnostics, runs the offline tests, and the app closes itself
# EMULATOR_RUN=starts  presses + and then Exit on the first screen, 20 times in a row (EMULATOR_STARTS)
# EMULATOR_RUN=kills   kills the app at a random moment while it changes a database, 200 times in a row (EMULATOR_KILLS)
# EMULATOR_RUN=gives-up makes the app give up in two ways, and expects a crash report of both
# EMULATOR_RUN=network runs the extensions over real HTTPS, against a server on this machine with made-up answers
# EMULATOR_RUN=screens walks through the screens as tests/screens/*.txt say, with an invented store and invented sites
# EMULATOR_RUN=live    the same on the four real sites. By hand only: they are other people's servers
#
# It proves that the app starts and draws, that the extensions run on the Switch's processor code, that files work and that
# the app closes. It says nothing about the console's speed or memory limits. Pictures: .emulator/screen-*.png
set -euo pipefail
NRO="$(realpath "$1")"
ELF="${2:+$(realpath "$2")}"
cd "$(dirname "$0")/.."
VERSION=1.4.0
SHA256=a1fba9f2036af5bb8550b92b8aeaf3e5aba3ff5cdab9438bc64236a19307eeb9
LIMIT="${EMULATOR_LIMIT:-600}"
MODE="${EMULATOR_RUN:-tests}"
WORK="${EMULATOR_DIR:-$PWD/.emulator}"
mkdir -p "$WORK"

if [ ! -d "$WORK/app" ]; then
    curl -fsSL --retry 3 -o "$WORK/ryujinx.tar.gz" \
        "https://git.ryujinx.app/projects/Ryubing/releases/download/$VERSION/ryujinx-$VERSION-linux_x64.tar.gz"
    echo "$SHA256  $WORK/ryujinx.tar.gz" | sha256sum --check
    mkdir "$WORK/app" && tar xzf "$WORK/ryujinx.tar.gz" -C "$WORK/app"
fi
EMULATOR="$(find "$WORK/app" -type f -name Ryujinx | head -1)"
chmod +x "$EMULATOR"

# A fresh virtual SD card.
export XDG_CONFIG_HOME="$WORK/config"
CARD="$XDG_CONFIG_HOME/Ryujinx/sdcard/switch/asobiyomi"
rm -rf "$XDG_CONFIG_HOME" "$WORK"/screen-*.png "$WORK"/ended-*.log && mkdir -p "$CARD/extensions"
if [ "$MODE" = tests ]; then
    cp fixtures/*.apk "$CARD/extensions/"
    echo tests > "$CARD/autorun"
elif [ "$MODE" = kills ]; then
    echo writes > "$CARD/autorun"
elif [ "$MODE" = screens ]; then
    cargo run -q --release --locked -p asobi-core --example make-test-store -- fixtures "$CARD/test-sites"
elif [ "$MODE" = live ]; then
    cp fixtures/*"${EMULATOR_ONLY:-}"*.apk "$CARD/extensions/"
    echo network > "$CARD/autorun"
    # A machine behind a proxy, such as Claude's cloud machines.
    if [ -n "${HTTPS_PROXY:-}" ]; then
        cp "${SSL_CERT_FILE:-/etc/ssl/certs/ca-certificates.crt}" "$CARD/ca.pem"
        echo "{\"proxy\": \"$HTTPS_PROXY\", \"certificates\": \"ca.pem\"}" > "$CARD/network.json"
    fi
elif [ "$MODE" = network ]; then
    cp fixtures/*.apk "$CARD/extensions/"
    echo network > "$CARD/autorun"
    cargo build --release --locked -p asobi-testsites
    PROXY="$WORK/proxy-$$"
    # One of the four sites can't prove who it is, and one speaks only TLS 1.3.
    python3 -I tools/test-proxy.py "$PROXY" "$PROXY.port" target/release/answer --strangers mangapill.com \
        --newest mangadex.org > "$WORK/proxy.log" 2>&1 &
    PROXY_RUN=$!
    trap 'kill $PROXY_RUN 2>/dev/null || true' EXIT
    for _ in $(seq 100); do [ -s "$PROXY.port" ] && break; sleep 0.1; done
    cp "$PROXY/ca.pem" "$CARD/"
    echo "{\"proxy\": \"http://127.0.0.1:$(cat "$PROXY.port")\", \"certificates\": \"ca.pem\"}" > "$CARD/network.json"
fi

# Ryubing refuses to run as root, which is what cloud machines and containers often are: then an ordinary user runs it.
AS_USER=()
if [ "$(id -u)" = 0 ]; then
    id asobi-emulator >/dev/null 2>&1 || useradd --system --create-home asobi-emulator
    # Its own copy: the user may not be able to read the repository.
    cp "$NRO" "$WORK/app.nro" && NRO="$WORK/app.nro"
    chown -R asobi-emulator "$WORK"
    AS_USER=(setpriv --reuid=asobi-emulator --regid=asobi-emulator --clear-groups env HOME=/home/asobi-emulator)
fi

# The virtual screen. It picks its own free number.
Xvfb -displayfd 3 -screen 0 1280x720x24 -nolisten tcp 3> "$WORK/display" 2> "$WORK/xvfb.log" &
SCREEN=$!
RUN=
stop_all() {
    [ -z "$RUN" ] || kill "$RUN" 2>/dev/null || true
    kill $SCREEN ${PROXY_RUN:-} 2>/dev/null || true
}
trap stop_all EXIT
for _ in $(seq 100); do [ -s "$WORK/display" ] && break; sleep 0.1; done
export DISPLAY=":$(cat "$WORK/display")"

# How many lines of the app's log match.
said() { cat "$CARD/log.txt" 2>/dev/null | grep -cE "$1" || true; }
broken() { grep -qaE 'Unhandled exception|InvalidAccessHandler|GuestBrokeExecution' "$WORK/emulator.log"; }

# One run of the app: start the emulator, press + and then Exit if asked to, and stop the emulator once the app has ended.
run_once() {
    local name=$1 press=$2 before shown=
    before=$(said '^core stopped')
    # When to take the picture: once the library is there, because the menu beside it is drawn earlier. With tests the first screen is
    # gone at once, so once they are under way.
    local moment='^screen library' ; [ "$MODE" = starts ] || moment='^ 20 pages'
    [ "$MODE" != screens ] || moment='^never'
    [[ "$MODE" != network && "$MODE" != live ]] || moment='^(FAILED|OK)'
    local moments=$(said "$moment")
    # Without a wrapper around it, so that RUN is the emulator itself.
    "${AS_USER[@]}" "$EMULATOR" --no-gui --memory-manager-mode SoftwarePageTable --enable-keyboard \
        --enable-internet-connection \
        "$NRO" > "$WORK/emulator.log" 2>&1 &
    RUN=$!
    local end=$((SECONDS + LIMIT))
    while kill -0 $RUN 2>/dev/null && [ $SECONDS -lt $end ]; do
        [ "$(said '^core stopped')" -gt "$before" ] && break
        [ "$(said '^PANIC')" -gt 0 ] && break
        # Long enough for it to write down where.
        broken && sleep 8 && break
        if [ -z "$shown" ] && [ "$(said "$moment")" -gt "$moments" ]; then
            shown=1
            # A busy machine may still be fading the screen in: until then it has a handful of colours.
            for _ in $(seq 10); do
                sleep 1
                import -window root "$WORK/screen-$name.png" || true
                [ "$(identify -format %k "$WORK/screen-$name.png" 2>/dev/null || echo 0)" -lt 30 ] || break
            done
        fi
        if [ "$MODE" = screens ]; then
            if grant_wish "$CARD/log.txt" $((taken + 1)) "$WORK/screen-"; then taken=$((taken + 1)); fi
            sleep 0.1
            continue
        fi
        if [ -n "$shown" ] && [ "$press" = yes ]; then
            # + asks first. Then to the right, to Exit, and A, which is Z on the emulator's keyboard. If a key gets lost, once more.
            asked=$(said '^question: Exit Asobiyomi')
            xdotool key --delay 150 equal
            sleep 1.5
            [ "$(said '^question: Exit Asobiyomi')" -le "$asked" ] || xdotool key --delay 300 Right z
        fi
        sleep 0.5
    done
    # The emulator stays open after the app has closed. If it isn't, it crashed: keep what it said.
    sleep 1
    kill -0 $RUN 2>/dev/null || { echo "the emulator ended by itself in run $name"; cp "$WORK/emulator.log" "$WORK/ended-$name.log"; }
    kill $RUN 2>/dev/null || true
    wait $RUN 2>/dev/null || true
    RUN=
}

if [ "$MODE" = kills ]; then
    # Each start first checks what the kill before it left behind. The last start is only for that check.
    for i in $(seq $(("${EMULATOR_KILLS:-200}" + 1))); do
        "${AS_USER[@]}" "$EMULATOR" --no-gui --memory-manager-mode SoftwarePageTable "$NRO" > "$WORK/emulator.log" 2>&1 &
        RUN=$!
        end=$((SECONDS + 90))
        while kill -0 $RUN 2>/dev/null && [ $SECONDS -lt $end ] && [ "$(said '^found')" -lt "$i" ]; do sleep 0.1; done
        sleep "$(printf '%d.%03d' $((RANDOM % 2)) $((RANDOM % 1000)))"
        kill -KILL $RUN 2>/dev/null || true
        wait $RUN 2>/dev/null || true
        RUN=
        [ "$(said '^found')" = "$i" ] || break
        [ $((i % 20)) != 0 ] || echo "kill $i after ${SECONDS} s in total"
    done
elif [ "$MODE" = gives-up ]; then
    for how in abort fill; do
        echo $how > "$CARD/autorun"
        "${AS_USER[@]}" "$EMULATOR" --no-gui --memory-manager-mode SoftwarePageTable "$NRO" > "$WORK/emulator.log" 2>&1 &
        RUN=$!
        end=$((SECONDS + 120))
        while kill -0 $RUN 2>/dev/null && [ $SECONDS -lt $end ] && ! grep -qs '^memory' "$CARD/crash.txt"; do sleep 0.2; done
        kill $RUN 2>/dev/null || true
        wait $RUN 2>/dev/null || true
        RUN=
        [ ! -f "$CARD/crash.txt" ] || mv "$CARD/crash.txt" "$CARD/crash-$how.txt"
    done
elif [ "$MODE" = starts ]; then
    for i in $(seq "${EMULATOR_STARTS:-20}"); do
        run_once start-$i yes
        [ "$(said '^core stopped')" = "$i" ] || break
        echo "start $i: closed after ${SECONDS} s in total"
    done
elif [ "$MODE" = screens ]; then
    source tools/script-wishes.sh
    EMULATOR_SCRIPTS="${EMULATOR_SCRIPTS:-$(grep -L '^# only on a PC' tests/screens/*.txt)}"
    taken=0 pictures=0
    # As in test-screens.sh: "# after X" goes on with a copy of what X left, and a script without it starts on a card with only the store.
    # The log stays, because it is checked as a whole.
    LEFT="$WORK/left"
    leave() { mkdir -p "$LEFT/$1" && cp -r "$CARD/." "$LEFT/$1/" && rm -f "$LEFT/$1/log.txt"; }
    rm -rf "$LEFT/the-store" && leave the-store
    for script in $EMULATOR_SCRIPTS; do
        name="$(basename "$script" .txt)"
        before="$(sed -nE 's/^# after ([^ :]+).*/\1/p' "$script" | head -1)"
        [ -d "$LEFT/${before:-the-store}" ] || { echo "WRONG $name: run $before first"; exit 1; }
        find "$CARD" -mindepth 1 -maxdepth 1 ! -name log.txt -exec rm -rf {} +
        cp -r "$LEFT/${before:-the-store}/." "$CARD/"
        tools/prepare-script.sh "$script" "$CARD" && chmod -R a+rwX "$CARD"
        # How long an answer keeps the interface busy says nothing here: an empty one takes up to 0.4 s.
        sed -i '/^never steps of an answer/d' "$CARD/script"
        run_once "$name" no
        # Only what another script goes on with.
        rm -rf "$LEFT/$name"
        if grep -qE "^# after $name(:| |\$)" tests/screens/*.txt; then leave "$name"; fi
    done
else
    run_once "$MODE" no
fi

echo "===== the app's log"
cat "$CARD/log.txt" 2>/dev/null || echo "(none: the app did not get as far as opening it)"
echo "===== the emulator's warnings and errors"
# Without the emulator's own call stacks, which hide everything else.
grep -aE '\|[EWG]\|' "$WORK/emulator.log" | grep -vE ' at (Ryujinx|System|ARMeilleure|DynamicClass)' | cut -c1-240 | head -60 || true
echo "===== the last lines of the emulator's log"
tail -n 25 "$WORK/emulator.log" | cut -c1-210
if grep -qa InvalidAccessHandler "$WORK/emulator.log"; then
    echo "===== where the app crashed"
    grep -aE -A46 'Guest (stack trace|registers)|PrintGuest|^ *(X[0-9]+|FP|LR|SP|PC)[ :]|0x[0-9a-f]+ .*:0x' "$WORK/emulator.log" \
        | grep -vE ' at (Ryujinx|System|ARMeilleure|DynamicClass)' | cut -c1-200 | head -90 || true
    if [ -n "$ELF" ]; then
        # Lines like "asobiyomi:0x1234 (...)" are offsets into the .elf.
        grep -aoE '[A-Za-z0-9_-]+:0x[0-9a-f]+' "$WORK/emulator.log" | sed 's/.*://' | awk '!seen[$0]++' | head -24 \
            | while read -r at; do echo "$at $(llvm-addr2line-18 -f -C -e "$ELF" "$at" | tr '\n' ' ')"; done
    fi
fi
echo "===== result"
python3 tools/check-emulator-run.py "$MODE" "$CARD" "$WORK" \
    "$([ "$MODE" = kills ] && echo "${EMULATOR_KILLS:-200}" || { [ "$MODE" = screens ] && wc -w <<< "$(echo $EMULATOR_SCRIPTS)"; } || echo "${EMULATOR_STARTS:-20}")"
