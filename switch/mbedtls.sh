# Sourced by build.sh before curl.sh: our own mbedTLS in $MBEDTLS_DIR, built once for each version (D33). devkitPro's is 2.28, which
# ends at TLS 1.2, and sites such as MangaDex accept nothing below TLS 1.3.
MBEDTLS_VERSION=3.6.8
# The number at the end is for our own settings: raise it when they change.
export MBEDTLS_DIR="$WORK/mbedtls-$MBEDTLS_VERSION-1"
if [ ! -f "$MBEDTLS_DIR/lib/libmbedtls.a" ]; then
    curl -fsSL --retry 3 -o "$WORK/mbedtls.tar.bz2" \
        "https://github.com/Mbed-TLS/mbedtls/releases/download/mbedtls-$MBEDTLS_VERSION/mbedtls-$MBEDTLS_VERSION.tar.bz2"
    echo "bc54b818e87f49c0b3281dd85d24adaede0e63b4e822e3fbd49c005a38b9595b  $WORK/mbedtls.tar.bz2" | sha256sum --check
    # Always the same folder: its name ends up in the app, and a new one each time would make the cache useless.
    MBEDTLS_SOURCE="$WORK/mbedtls-source"
    rm -rf "$MBEDTLS_SOURCE" && mkdir "$MBEDTLS_SOURCE"
    tar xjf "$WORK/mbedtls.tar.bz2" -C "$MBEDTLS_SOURCE" --strip-components=1
    # The random source and the clock are in nx.c. Several threads connect at once, so it needs locks. It keeps no files, and curl has
    # its own sockets.
    CONFIG="$MBEDTLS_SOURCE/include/mbedtls/mbedtls_config.h"
    for name in NO_PLATFORM_ENTROPY ENTROPY_HARDWARE_ALT PLATFORM_MS_TIME_ALT THREADING_C THREADING_PTHREAD; do
        python3 "$MBEDTLS_SOURCE/scripts/config.py" -f "$CONFIG" set "MBEDTLS_$name"
    done
    for name in NET_C TIMING_C FS_IO PSA_CRYPTO_STORAGE_C PSA_ITS_FILE_C SELF_TEST; do
        python3 "$MBEDTLS_SOURCE/scripts/config.py" -f "$CONFIG" unset "MBEDTLS_$name"
    done
    cmake -S "$MBEDTLS_SOURCE" -B "$MBEDTLS_SOURCE/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$DEVKITPRO/cmake/Switch.cmake" -DCMAKE_INSTALL_PREFIX="$MBEDTLS_DIR" \
        -DENABLE_PROGRAMS=OFF -DENABLE_TESTING=OFF -DMBEDTLS_FATAL_WARNINGS=OFF
    cmake --build "$MBEDTLS_SOURCE/build" --target install
fi
