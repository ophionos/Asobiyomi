#!/usr/bin/env bash
# Builds build/browser-test/asobiyomi-browser-test.nro, the test app for issue #29. Needs devkitPro (devkitA64, libnx, switch-tools)
# or Docker: without devkitPro it runs itself in the image that GitHub uses.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
DEVKITPRO="${DEVKITPRO:-/opt/devkitpro}"
if [ ! -d "$DEVKITPRO/libnx" ]; then
    IMAGE="$(sed -n 's/^ *container: //p' "$ROOT/.github/workflows/switch.yml")"
    exec docker run --rm --network none -u "$(id -u):$(id -g)" -v "$ROOT:$ROOT" "$IMAGE" "$HERE/build.sh"
fi
OUT="$ROOT/build/browser-test"
NAME="$OUT/asobiyomi-browser-test"
mkdir -p "$OUT"
"$DEVKITPRO/devkitA64/bin/aarch64-none-elf-gcc" -std=gnu11 -O2 -g -Wall -Wextra -Werror -ffunction-sections \
    -march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE -D__SWITCH__ -I"$DEVKITPRO/libnx/include" \
    "$HERE/main.c" "$HERE/server.c" -o "$NAME.elf" \
    -specs="$DEVKITPRO/libnx/switch.specs" -L"$DEVKITPRO/libnx/lib" -Wl,--gc-sections -lnx
"$DEVKITPRO/tools/bin/nacptool" --create "Asobiyomi browser test" "Asobiyomi" "1" "$NAME.nacp"
"$DEVKITPRO/tools/bin/elf2nro" "$NAME.elf" "$NAME.nro" --icon="$DEVKITPRO/libnx/default_icon.jpg" --nacp="$NAME.nacp"
ls -l "$NAME.nro"
