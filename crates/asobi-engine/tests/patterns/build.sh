#!/usr/bin/env bash
# Makes patterns.dex from Patterns.java, as in ../in_hand/build.sh. First it runs the same on this computer's Java.
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
javac -nowarn -source 8 -target 8 -XDstringConcat=inline -d "$out" Patterns.java
java -cp "$out" Patterns
(cd "$out" && dalvik-exchange --dex --min-sdk-version=26 --output=patterns.dex Patterns.class)
cp "$out/patterns.dex" .
