#!/usr/bin/env bash
# All Rust tests, like `cargo test --release -- --test-threads=1`, but several test files at once: most of them wait more than they work.
# Within a file one test runs after the other. Files that measure time or memory run afterwards, each alone.
# Usage: tools/test-core.sh [part of a file's name...]    (needs tools/fetch-fixtures.sh)
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/compiler-cache.sh
ALONE=" reading several_at_once memory big_catalog "
OUT="$PWD/build/core-tests"
rm -rf "$OUT" && mkdir -p "$OUT"
# Each test program, as "name folder program". Tests start in the folder of their crate.
cargo test --release --locked --no-run --message-format=json-render-diagnostics > "$OUT/built.json"
python3 - "$OUT/built.json" > "$OUT/list" <<'P'
import json, os, sys
for line in open(sys.argv[1]):
    m = json.loads(line)
    if m.get("reason") == "compiler-artifact" and m["profile"]["test"] and m.get("executable"):
        folder = os.path.dirname(m["manifest_path"])
        crate, name = os.path.basename(folder), m["target"]["name"]
        kind = m["target"]["kind"][0]
        print(crate, name if kind == "test" else f"{name}({kind})", folder, m["executable"])
P
# The invented store, made once for all, by the program that was just built: each file would compile it again and wait for the others.
maker="$(python3 -c '
import json, sys
print(next(m["executable"] for m in map(json.loads, open(sys.argv[1])) if m.get("executable") and m["target"]["name"] == "make-test-store"))' "$OUT/built.json")"
"$maker" fixtures "$OUT/store" > "$OUT/store.txt" 2>&1 || { cat "$OUT/store.txt"; echo "WRONG run tools/fetch-fixtures.sh first"; exit 1; }
export ASOBI_TEST_STORE="$OUT/store"
[ -s "$OUT/list" ] || { echo "WRONG no tests were found"; exit 1; }

# The tests of one file, and what they said when they have ended.
one() {
    local crate="$1" name="$2" folder="$3" program="$4" result=0 started=$SECONDS
    (cd "$folder" && CARGO_MANIFEST_DIR="$folder" "$program" --nocapture --test-threads=1) > "$OUT/$crate-$name.txt" 2>&1 || result=$?
    if [ $result = 0 ]; then
        echo "ok    $crate $name: $(sed -nE 's/^test result: ok\. (.*); 0 measured.*/\1/p' "$OUT/$crate-$name.txt"), $((SECONDS - started)) s"
    else
        echo "WRONG $crate $name"; cat "$OUT/$crate-$name.txt"
    fi
    return $result
}
failed=0 count=0 all=() alone=()
while read -r crate name folder program; do
    if [ $# -gt 0 ]; then
        wanted=no
        for part in "$@"; do case "$name" in *"$part"*) wanted=yes ;; esac; done
        [ $wanted = yes ] || continue
    fi
    count=$((count + 1))
    case "$ALONE" in *" $name "*) alone+=("$crate $name $folder $program"); continue ;; esac
    # No more at once than there are processors.
    while [ "$(jobs -rp | wc -l)" -ge "$(nproc)" ]; do sleep 0.1; done
    one "$crate" "$name" "$folder" "$program" &
    all+=($!)
done < "$OUT/list"
for id in "${all[@]}"; do wait "$id" || failed=1; done
for line in "${alone[@]}"; do one $line || failed=1; done
[ $count -gt 0 ] || { echo "WRONG no test file has that name"; exit 1; }
# Examples in comments, which are no programs of their own.
if [ $# = 0 ]; then cargo test -q --release --locked --doc > "$OUT/comments.txt" 2>&1 || { cat "$OUT/comments.txt"; failed=1; }; fi
[ $failed = 0 ] && echo "ok    $count test files" || echo "WRONG some tests failed"
exit $failed
