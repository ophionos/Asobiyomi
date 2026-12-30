#!/usr/bin/env bash
# Builds asobiyomi-test.nro. Needs devkitPro (devkitA64, libnx, switch-tools, switch-curl) and rustup with the nightly
# named in env.sh plus rust-src. GitHub does this for you: .github/workflows/switch.yml.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
. "$ROOT/switch/env.sh"
export ASOBI_CURL_LIBS="$("$DEVKITPRO/portlibs/switch/bin/aarch64-none-elf-pkg-config" --libs --static libcurl)"
echo "curl needs: $ASOBI_CURL_LIBS"
cd "$ROOT/switch/app"
"$A64-gcc" $FLAGS -O2 -c src/tls_first.c -o "$WORK/tls_first.o"
cargo rustc --release --locked $BUILD_STD -- -Zpre-link-args="$WORK/tls_first.o"
OUT="$ROOT/switch/app/target"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
# hbmenu and loaders refuse an .nro without this name-and-version block.
"$DEVKITPRO/tools/bin/nacptool" --create "Asobiyomi test" "ophionos" "$VERSION" "$OUT/asobiyomi-test.nacp"
"$DEVKITPRO/tools/bin/elf2nro" "$OUT/aarch64-nintendo-switch-newlib/release/asobiyomi-test.elf" \
    "$OUT/asobiyomi-test.nro" --nacp="$OUT/asobiyomi-test.nacp" --icon="$DEVKITPRO/libnx/default_icon.jpg"
ls -l "$OUT/asobiyomi-test.nro"
python3 "$ROOT/switch/check-nro.py" "$OUT/asobiyomi-test.nro" \
    "$OUT/aarch64-nintendo-switch-newlib/release/asobiyomi-test.elf" "$DEVKITPRO/devkitA64/bin/aarch64-none-elf-nm"
sha256sum "$OUT/asobiyomi-test.nro"
