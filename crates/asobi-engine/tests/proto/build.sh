#!/usr/bin/env bash
# Makes proto.dex from Proto.java, as in ../in_hand/build.sh.
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
javac -nowarn -source 8 -target 8 -XDstringConcat=inline -d "$out" Proto.java $(find stubs -name '*.java')
(cd "$out" && dalvik-exchange --dex --min-sdk-version=26 --output=proto.dex Proto*.class)
cp "$out/proto.dex" .
