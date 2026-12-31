#!/usr/bin/env bash
# Makes awkward.dex from Generated.java, as in ../in_hand/build.sh.
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
javac -nowarn -source 8 -target 8 -XDstringConcat=inline -d "$out" Generated.java $(find stubs -name '*.java')
(cd "$out" && dalvik-exchange --dex --min-sdk-version=26 --output=awkward.dex keiyoushi/source/*.class)
cp "$out/awkward.dex" .
