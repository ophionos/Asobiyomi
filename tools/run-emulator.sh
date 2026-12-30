#!/usr/bin/env bash
# Runs the test app in the Ryubing emulator without a screen, keys or firmware, and checks what it did.
# Usage: tools/run-emulator.sh app.nro [app.elf]    (Linux x64. Needs xvfb, a software Vulkan driver and python3-pil.)
#
# It proves that the app starts, that the extensions run on the Switch's processor code and that files work. It says
# nothing about the console's speed or memory limits.
set -euo pipefail
NRO="$(realpath "$1")"
ELF="${2:+$(realpath "$2")}"
cd "$(dirname "$0")/.."
VERSION=1.4.0
SHA256=a1fba9f2036af5bb8550b92b8aeaf3e5aba3ff5cdab9438bc64236a19307eeb9
LIMIT="${EMULATOR_LIMIT:-600}"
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
rm -rf "$XDG_CONFIG_HOME" && mkdir -p "$CARD/extensions"
cp fixtures/*.apk "$CARD/extensions/"
touch "$CARD/autorun"

xvfb-run -a -s "-screen 0 1280x720x24" timeout --kill-after=10 "$LIMIT" "$EMULATOR" --no-gui \
    --memory-manager-mode SoftwarePageTable --enable-keyboard "$NRO" > "$WORK/emulator.log" 2>&1 &
RUN=$!
# The emulator stays open after the app has closed, so stop it once the app says it is done.
while kill -0 $RUN 2>/dev/null; do
    if grep -qsE '^(autorun finished|PANIC)' "$CARD/log.txt"; then sleep 5; pkill -x Ryujinx || true; break; fi
    if grep -qE 'Unhandled exception|InvalidAccessHandler|GuestBrokeExecution' "$WORK/emulator.log"; then
        sleep 5; pkill -x Ryujinx || true; break
    fi
    sleep 2
done
wait $RUN || true

echo "===== the app's log"
cat "$CARD/log.txt" 2>/dev/null || echo "(none: the app did not get as far as opening it)"
echo "===== the emulator's warnings and errors"
# Without the emulator's own call stacks, which hide everything else.
grep -aE '\|[EWG]\|' "$WORK/emulator.log" | grep -vE ' at (Ryujinx|System|ARMeilleure|DynamicClass)' | cut -c1-240 | head -60 || true
echo "===== the last lines of the emulator's log"
tail -n 45 "$WORK/emulator.log" | cut -c1-210
if grep -qa InvalidAccessHandler "$WORK/emulator.log"; then
    echo "===== where the app crashed"
    grep -aE -A46 'Guest (stack trace|registers)|PrintGuest|^ *(X[0-9]+|FP|LR|SP|PC)[ :]|0x[0-9a-f]+ .*:0x' "$WORK/emulator.log" \
        | grep -vE ' at (Ryujinx|System|ARMeilleure|DynamicClass)' | cut -c1-200 | head -90 || true
    if [ -n "$ELF" ]; then
        # Lines like "asobiyomi-test:0x1234 (...)" are offsets into the .elf.
        grep -aoE '[A-Za-z0-9_-]+:0x[0-9a-f]+' "$WORK/emulator.log" | sed 's/.*://' | awk '!seen[$0]++' | head -24 \
            | while read -r at; do echo "$at $(llvm-addr2line-18 -f -C -e "$ELF" "$at" | tr '\n' ' ')"; done
    fi
fi
echo "===== result"
python3 tools/check-emulator-run.py "$CARD"
