# Sourced by build.sh after env.sh: our own curl in $CURL_DIR, built once for each version (D22). devkitPro's is from 2020 and
# leaves certificates to the console's system, so HTTPS would depend on its firmware and fail in an emulator. Ours uses
# our mbedTLS (mbedtls.sh) and the list of certificates in crates/asobi-net.
CURL_VERSION=8.12.1
export CURL_DIR="$WORK/curl-$CURL_VERSION-$(basename "$MBEDTLS_DIR")"
if [ ! -f "$CURL_DIR/lib/libcurl.a" ]; then
    curl -fsSL --retry 3 -o "$WORK/curl.tar.xz" \
        "https://github.com/curl/curl/releases/download/curl-${CURL_VERSION//./_}/curl-$CURL_VERSION.tar.xz"
    echo "0341f1ed97a26c811abaebd37d62b833956792b7607ea3f15d001613c76de202  $WORK/curl.tar.xz" | sha256sum --check
    CURL_SOURCE="$(mktemp -d "$WORK/curl-source-XXXXXX")"
    tar xJf "$WORK/curl.tar.xz" -C "$CURL_SOURCE" --strip-components=1
    cmake -S "$CURL_SOURCE" -B "$CURL_SOURCE/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$DEVKITPRO/cmake/Switch.cmake" -DCMAKE_INSTALL_PREFIX="$CURL_DIR" \
        -DBUILD_SHARED_LIBS=OFF -DBUILD_STATIC_LIBS=ON -DBUILD_CURL_EXE=OFF -DBUILD_LIBCURL_DOCS=OFF -DBUILD_MISC_DOCS=OFF \
        -DENABLE_CURL_MANUAL=OFF -DBUILD_TESTING=OFF -DHTTP_ONLY=ON -DENABLE_THREADED_RESOLVER=ON -DENABLE_IPV6=OFF \
        -DENABLE_UNIX_SOCKETS=OFF -DCURL_USE_OPENSSL=OFF -DCURL_USE_MBEDTLS=ON \
        -DMBEDTLS_INCLUDE_DIR="$MBEDTLS_DIR/include" -DMBEDTLS_LIBRARY="$MBEDTLS_DIR/lib/libmbedtls.a" \
        -DMBEDX509_LIBRARY="$MBEDTLS_DIR/lib/libmbedx509.a" -DMBEDCRYPTO_LIBRARY="$MBEDTLS_DIR/lib/libmbedcrypto.a" \
        -DCURL_ZLIB=ON -DCURL_BROTLI=OFF -DCURL_ZSTD=OFF \
        -DCURL_USE_LIBPSL=OFF -DCURL_USE_LIBSSH2=OFF -DUSE_LIBIDN2=OFF -DUSE_NGHTTP2=OFF -DCURL_DISABLE_NTLM=ON \
        -DCURL_DISABLE_SOCKETPAIR=ON -DHAVE_SOCKETPAIR=0 -DCURL_DISABLE_MIME=ON -DPICKY_COMPILER=OFF \
        -DCURL_CA_BUNDLE=none -DCURL_CA_PATH=none
    cmake --build "$CURL_SOURCE/build" --target install
fi
