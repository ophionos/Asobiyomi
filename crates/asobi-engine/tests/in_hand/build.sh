#!/usr/bin/env bash
# Makes in_hand.dex from InHand.java. Needs javac, and dalvik-exchange from the package of that name. The stubs only stand in for what
# dexvm has itself.
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
javac -nowarn -source 8 -target 8 -XDstringConcat=inline -d "$out" InHand.java $(find stubs -name '*.java')
# The one interface that dexvm has no class for.
(cd "$out" && dalvik-exchange --dex --min-sdk-version=26 --output=in_hand.dex InHand*.class rx/functions/Func1.class)
cp "$out/in_hand.dex" .
