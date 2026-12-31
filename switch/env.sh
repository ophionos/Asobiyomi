# Sourced by build.sh: the pinned nightly Rust, devkitPro's C compiler for crates that build C, and Rust's standard
# library built for the Switch.
#
# Rust's official Switch target has no std, which dexvm needs. std does support Horizon on newlib (the 3DS), so
# aarch64-nintendo-switch-newlib.json describes the Switch that way. The libc crate's Horizon types are the 3DS's, so
# std and our crates both get a patched copy (libc-0.2.186-switch.patch). -Zbuild-std takes std's dependencies from the
# toolchain's own source, not from our [patch], so a private copy of that source points at the same libc.
#
# The target file, the libc patch and this method come from wotlk-nx (MIT or Apache-2.0, see CREDITS.md).
: "${ROOT:?set ROOT to the repository before sourcing env.sh}"
export DEVKITPRO="${DEVKITPRO:-/opt/devkitpro}"
export RUSTUP_TOOLCHAIN=nightly-2026-07-02
WORK="$ROOT/switch/.build"
LIBC_VERSION=0.2.186
mkdir -p "$WORK"

if [ ! -f "$WORK/libc/.patched" ]; then
    rm -rf "$WORK/libc"
    curl -fsSL --retry 3 -o "$WORK/libc.crate" "https://static.crates.io/crates/libc/libc-$LIBC_VERSION.crate"
    echo "68ab91017fe16c622486840e4c83c9a37afeff978bd239b5293d61ece587de66  $WORK/libc.crate" | sha256sum --check
    tar xzf "$WORK/libc.crate" -C "$WORK" && mv "$WORK/libc-$LIBC_VERSION" "$WORK/libc"
    patch -s -d "$WORK/libc" -p1 < "$ROOT/switch/libc-$LIBC_VERSION-switch.patch"
    touch "$WORK/libc/.patched"
fi
[ "${LIBC_ONLY:-0}" = 1 ] && return 0

STD="$WORK/rust-src/library"
if [ ! -f "$STD/.patched" ]; then
    rm -rf "$WORK/rust-src" && mkdir -p "$WORK/rust-src"
    cp -r "$(rustc --print sysroot)/lib/rustlib/src/rust/library" "$WORK/rust-src/"
    # Cargo.toml ends with [patch.crates-io], so this line lands in it.
    printf '\nlibc = { path = "%s" }\n' "$WORK/libc" >> "$STD/Cargo.toml"
    python3 -I - "$STD/Cargo.lock" "$LIBC_VERSION" <<'PY'
import re, sys
path, version = sys.argv[1:]
text = open(path).read()
text, n = re.subn(r'name = "libc"\nversion = "[^"]+"\nsource = "[^"]+"\nchecksum = "[^"]+"\n',
                  f'name = "libc"\nversion = "{version}"\n', text)
assert n == 1, "libc not found in std's Cargo.lock"
open(path, "w").write(text)
PY
    touch "$STD/.patched"
fi
export __CARGO_TESTS_ONLY_SRC_ROOT="$STD"

A64="$DEVKITPRO/devkitA64/bin/aarch64-none-elf"
FLAGS="-march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE -D__SWITCH__ -I$DEVKITPRO/libnx/include -I$DEVKITPRO/portlibs/switch/include"
export CC_aarch64_nintendo_switch_newlib="$A64-gcc"
export AR_aarch64_nintendo_switch_newlib="$A64-ar"
export CFLAGS_aarch64_nintendo_switch_newlib="$FLAGS"
# SQLite without its own file code and temporary files: crates/asobi-db/src/vfs.rs has the file code (D21).
export LIBSQLITE3_FLAGS="-DSQLITE_OS_OTHER=1 -DSQLITE_TEMP_STORE=3 -DSQLITE_OMIT_LOAD_EXTENSION"
# getrandom doesn't know this target: core/src/lib.rs gives it the system's random source. Frame pointers make Atmosphère's
# crash reports readable.
export CARGO_TARGET_AARCH64_NINTENDO_SWITCH_NEWLIB_RUSTFLAGS='--cfg getrandom_backend="custom" -C target-cpu=cortex-a57 -C force-frame-pointers=yes'
BUILD_STD="-Zbuild-std=std,panic_abort -Zjson-target-spec --target $ROOT/switch/aarch64-nintendo-switch-newlib.json"
