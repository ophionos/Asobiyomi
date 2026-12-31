#!/usr/bin/env bash
# Runs switch/build.sh in the devkitPro image that GitHub uses. Needs Docker, and rustup on this machine with the nightly named
# in switch/env.sh plus rust-src: the image has no Rust, so it borrows yours.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="$(sed -n 's/^ *container: //p' "$ROOT/.github/workflows/switch.yml")"
CARGO="${CARGO_HOME:-$HOME/.cargo}"
RUSTUP="${RUSTUP_HOME:-$HOME/.rustup}"
OPTIONS=(--rm --network host -v "$ROOT:$ROOT" -w "$ROOT" -v "$CARGO:$CARGO" -v "$RUSTUP:$RUSTUP"
    -e CARGO_HOME="$CARGO" -e RUSTUP_HOME="$RUSTUP" -e ASOBI_OPENGL -e ASOBI_CACHE
    -e PATH="$CARGO/bin:/opt/devkitpro/tools/bin:/usr/local/bin:/usr/bin:/bin")
# A machine behind a proxy with its own certificate, such as Claude's cloud machines.
if [ -n "${HTTPS_PROXY:-}" ]; then OPTIONS+=(-e HTTPS_PROXY -e NO_PROXY); fi
if [ -n "${SSL_CERT_FILE:-}" ]; then
    OPTIONS+=(-v "$(realpath "$SSL_CERT_FILE"):/proxy-ca.crt:ro")
    for name in SSL_CERT_FILE CURL_CA_BUNDLE CARGO_HTTP_CAINFO GIT_SSL_CAINFO; do OPTIONS+=(-e "$name=/proxy-ca.crt"); done
fi
exec docker run "${OPTIONS[@]}" "$IMAGE" switch/build.sh
