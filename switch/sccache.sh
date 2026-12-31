# Sourced by build.sh after env.sh: compiled code comes from a cache that goes by content, in switch/.build. The build image has no
# sccache that knows our Rust, so this downloads one. ASOBI_CACHE=no does without.
SCCACHE_VERSION=0.23.0
if [ "${ASOBI_CACHE:-yes}" != no ] && [ "$(uname -m)" = x86_64 ]; then
    # The file must be called sccache: under another name it takes itself for a compiler and waits for itself for ever.
    SCCACHE="$WORK/sccache-$SCCACHE_VERSION/sccache"
    if [ ! -x "$SCCACHE" ]; then
        NAME="sccache-v$SCCACHE_VERSION-x86_64-unknown-linux-musl"
        curl -fsSL --retry 3 -o "$WORK/sccache.tar.gz" "https://github.com/mozilla/sccache/releases/download/v$SCCACHE_VERSION/$NAME.tar.gz"
        echo "14a7dbbc66390341a5107c442d01e2c79b384d9730eaa5e480c7fbb75133fecb  $WORK/sccache.tar.gz" | sha256sum --check
        mkdir -p "${SCCACHE%/*}"
        tar xzf "$WORK/sccache.tar.gz" -C "${SCCACHE%/*}" --strip-components=1 "$NAME/sccache"
    fi
    export SCCACHE_DIR="$WORK/sccache-results" SCCACHE_CACHE_SIZE="${SCCACHE_CACHE_SIZE:-600M}"
    # Its own helper process, not one that runs already with other settings.
    export SCCACHE_SERVER_UDS="$(mktemp -u /tmp/sccache-XXXXXX.sock)"
    # Started here: if ninja's first compiler call started it, ninja would wait for it to end, which it never does.
    timeout 30 "$SCCACHE" --start-server > /dev/null 2>&1 < /dev/null
    export RUSTC_WRAPPER="$SCCACHE" CMAKE_C_COMPILER_LAUNCHER="$SCCACHE" CMAKE_CXX_COMPILER_LAUNCHER="$SCCACHE"
    trap '"$SCCACHE" --show-stats | grep -E "^Cache (hits|misses)  "; "$SCCACHE" --stop-server > /dev/null 2>&1 || true' EXIT
fi
