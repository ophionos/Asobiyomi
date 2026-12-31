# Sourced by build.sh after env.sh: our own curl in $CURL_DIR, built once for each version (D22). devkitPro's is from 2020 and
# leaves certificates to the console's system, so HTTPS would depend on its firmware and fail in an emulator. Ours uses
# our mbedTLS (mbedtls.sh) and the list of certificates in crates/asobi-net.
CURL_VERSION=8.24.0
export CURL_DIR="$WORK/curl-$CURL_VERSION-$(basename "$MBEDTLS_DIR")-2"
if [ ! -f "$CURL_DIR/lib/libcurl.a" ]; then
    curl -fsSL --retry 3 -o "$WORK/curl.tar.xz" \
        "https://github.com/curl/curl/releases/download/curl-${CURL_VERSION//./_}/curl-$CURL_VERSION.tar.xz"
    echo "fc2186817a3966cc99567da5d7284bcd5ed0538d654a634f666ebeeeebe4b174  $WORK/curl.tar.xz" | sha256sum --check
    # Always the same folder: its name ends up in the app, and a new one each time would make the cache useless.
    CURL_SOURCE="$WORK/curl-source"
    rm -rf "$CURL_SOURCE" && mkdir "$CURL_SOURCE"
    tar xJf "$WORK/curl.tar.xz" -C "$CURL_SOURCE" --strip-components=1
    # New versions give up when the system refuses this setting, as the emulator does. It is about signals, which a Switch hasn't got.
    sed -i '/^#ifdef SO_NOSIGPIPE$/,/^#endif$/d' "$CURL_SOURCE/lib/curl_setup.h"
    if grep -q 'define USE_SO_NOSIGPIPE' "$CURL_SOURCE/lib/curl_setup.h"; then echo 'curl_setup.h has changed'; exit 1; fi
    cmake -S "$CURL_SOURCE" -B "$CURL_SOURCE/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$DEVKITPRO/cmake/Switch.cmake" -DCMAKE_INSTALL_PREFIX="$CURL_DIR" \
        -DBUILD_SHARED_LIBS=OFF -DBUILD_STATIC_LIBS=ON -DBUILD_CURL_EXE=OFF -DBUILD_LIBCURL_DOCS=OFF -DBUILD_MISC_DOCS=OFF \
        -DENABLE_CURL_MANUAL=OFF -DBUILD_TESTING=OFF -DENABLE_THREADED_RESOLVER=ON -DENABLE_IPV6=OFF \
        -DENABLE_UNIX_SOCKETS=OFF -DCURL_USE_OPENSSL=OFF -DCURL_USE_MBEDTLS=ON \
        -DMBEDTLS_INCLUDE_DIR="$MBEDTLS_DIR/include" -DMBEDTLS_LIBRARY="$MBEDTLS_DIR/lib/libmbedtls.a" \
        -DMBEDX509_LIBRARY="$MBEDTLS_DIR/lib/libmbedx509.a" -DMBEDCRYPTO_LIBRARY="$MBEDTLS_DIR/lib/libmbedcrypto.a" \
        -DCURL_ZLIB=ON -DCURL_BROTLI=OFF -DCURL_ZSTD=OFF \
        -DCURL_USE_LIBPSL=OFF -DCURL_USE_LIBSSH2=OFF -DUSE_LIBIDN2=OFF -DUSE_NGHTTP2=OFF \
        -DCURL_DISABLE_SOCKETPAIR=ON -DHAVE_SOCKETPAIR=0 -DCURL_DISABLE_MIME=ON -DPICKY_COMPILER=OFF \
        -DCURL_DISABLE_DICT=ON -DCURL_DISABLE_FILE=ON -DCURL_DISABLE_FTP=ON -DCURL_DISABLE_GOPHER=ON \
        -DCURL_DISABLE_IMAP=ON -DCURL_DISABLE_IPFS=ON -DCURL_DISABLE_LDAP=ON -DCURL_DISABLE_LDAPS=ON \
        -DCURL_DISABLE_MQTT=ON -DCURL_DISABLE_POP3=ON -DCURL_DISABLE_RTSP=ON -DCURL_DISABLE_SMTP=ON \
        -DCURL_DISABLE_TELNET=ON -DCURL_DISABLE_TFTP=ON -DCURL_DISABLE_WEBSOCKETS=ON \
        -DCURL_CA_BUNDLE=none -DCURL_CA_PATH=none
    cmake --build "$CURL_SOURCE/build" --target install
fi
