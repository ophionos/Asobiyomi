#!/usr/bin/env bash
# Builds asobiyomi.nro in build/switch. Needs devkitPro (devkitA64, libnx, deko3d, uam, switch-tools, switch-zlib), cmake,
# ninja, git, and rustup with the nightly named in env.sh plus rust-src. devkitPro's Docker image has everything except Rust:
# switch/build-in-docker.sh. GitHub does this too: .github/workflows/switch.yml.
#
# ASOBI_OPENGL=ON draws with OpenGL instead of deko3d, into build/switch-opengl.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
. "$ROOT/switch/env.sh"
. "$ROOT/switch/sccache.sh"
. "$ROOT/switch/mbedtls.sh"
. "$ROOT/switch/curl.sh"
OPENGL="${ASOBI_OPENGL:-OFF}"
OUT="$ROOT/build/switch"
[ "$OPENGL" = OFF ] || OUT="$OUT-opengl"

(cd "$ROOT/switch/core" && cargo build --release --locked $BUILD_STD)
cmake -S "$ROOT/app" -B "$OUT" -G Ninja -DCMAKE_BUILD_TYPE=Release -DASOBI_OPENGL="$OPENGL" \
    -DCMAKE_TOOLCHAIN_FILE="$DEVKITPRO/cmake/Switch.cmake" \
    -DASOBI_CORE="$ROOT/switch/core/target/aarch64-nintendo-switch-newlib/release/libasobi_switch.a" -DASOBI_CURL="$CURL_DIR/lib/libcurl.a" \
    -DASOBI_MBEDTLS="$MBEDTLS_DIR/lib"
cmake --build "$OUT"

ls -l "$OUT/asobiyomi.nro"
python3 "$ROOT/switch/check-nro.py" "$OUT/asobiyomi.nro" "$OUT/asobiyomi.elf" "$DEVKITPRO/devkitA64/bin/aarch64-none-elf-nm"
sha256sum "$OUT/asobiyomi.nro"
