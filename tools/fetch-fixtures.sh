#!/usr/bin/env bash
# Downloads the four Mihon extensions the tests run, into fixtures/ (git-ignored: this repository ships no sources).
# They come from dexvm-wasm's test corpus at a fixed commit, and each is checked against its SHA-256.
set -euo pipefail
cd "$(dirname "$0")/.."
BASE=https://raw.githubusercontent.com/Yswag/dexvm-wasm/c355b3d36ff4d518e102aa28b7d125ca42e9b642/test/fixtures
mkdir -p fixtures
while read -r sum name; do
    if ! echo "$sum  fixtures/$name" | sha256sum --check --status 2>/dev/null; then
        curl -fsSL --retry 3 --retry-all-errors -o "fixtures/$name" "$BASE/$name"
        echo "$sum  fixtures/$name" | sha256sum --check
    fi
done <<'LIST'
76b64e6bd9ff371b6fc26a0a1f61c2e8cfe4bd87dde8e89587228e167f832521 tachiyomi-en.mangapill-v1.6.1.apk
31471f9eebe2ab3581a5b04bece2b2a165ea63a9d364c4dd3e8901efed1d5056 tachiyomi-en.mangasushi-v1.6.72.apk
e9049cc86d2289565f228420777c2f09d1970b4753ed0dd999beb33719044b96 tachiyomi-all.mangadex-v1.6.9.apk
b178a2c1e68d32091d884db35718ffe65fa72a83c7c0bf0812b80a4c3e33cf25 tachiyomi-ja.shonenjumpplus-v1.6.3.apk
LIST
echo "fixtures/ is ready"
