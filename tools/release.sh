#!/usr/bin/env bash
# Packs a release from build/switch: a zip for the SD card, the .elf to read crash reports with, and their checksums, into build/release.
# Usage: tools/release.sh VERSION    (after switch/build.sh. VERSION as in crates/asobi-core/Cargo.toml)
# GitHub does it for a build that was tested there: .github/workflows/release.yml.
set -euo pipefail
cd "$(dirname "$0")/.."
version="${1:?which version, such as 0.1.0?}"
has="$(sed -n 's/^version = "\(.*\)"/\1/p' crates/asobi-core/Cargo.toml | head -1)"
[ "$version" = "$has" ] || { echo "crates/asobi-core/Cargo.toml says $has, not $version"; exit 1; }
grep -aq "$version" build/switch/asobiyomi.nro || { echo "build/switch/asobiyomi.nro is not version $version: build it again"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "there are changes that aren't committed"; exit 1; }
python3 tools/notices.py --check
python3 tools/check-docs.py
out=build/release/$version
mkdir -p "$out"
python3 - "$out/asobiyomi-$version.zip" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as z:
    for source, name in [("build/switch/asobiyomi.nro", "switch/asobiyomi.nro"), ("docs/GUIDE.md", "asobiyomi-guide.md"),
                         ("LICENSE", "asobiyomi-licence.txt"), ("CREDITS.md", "asobiyomi-credits.md")]:
        z.write(source, name)
PY
cp build/switch/asobiyomi.elf "$out/asobiyomi-$version.elf"
(cd "$out" && sha256sum *.zip *.elf > checksums.txt && cat checksums.txt)
