#!/usr/bin/env bash
# Asks Mihon itself about our backups (docs/specs/backups.md). It builds Mihon's own backup classes from its released code, lets them
#   1. write an invented backup,
#   2. read that one after our code has read and written it: both must say the same,
#   3. read it after it was restored into our library and a backup was made from that,
#   4. read one of ours in which everything is empty.
# Usage: tools/mihon-backup/run.sh [--keep]    --keep makes the invented backup the test file of the Rust tests.
# Needs Java, unzip and about 300 MB in build/. By hand only: GitHub runs the Rust tests with the kept file.
# For a new Mihon version: change VERSION and the numbers below to those in its gradle/libs.versions.toml, and the checksums.
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION=v0.21.3 KOTLIN=2.4.21 SERIALIZATION=1.12.0 OKIO=3.18.2
KEPT=crates/asobi-core/tests/backup/mihon.tachibk
B=build/mihon-backup
mkdir -p $B/jars

get() { # checksum, file, address
    echo "$1  $2" | sha256sum --check --status 2>/dev/null && return
    curl -fsSL --retry 5 --retry-delay 10 -o "$2" "$3"
    echo "$1  $2" | sha256sum --check
}
MAVEN=https://repo1.maven.org/maven2
X=org/jetbrains/kotlinx/kotlinx-serialization
get 7cc140e76daf416a0424a5557f99afd7ca89ebd463ea1101261e3e01c33e75cd $B/kotlin.zip \
    https://github.com/JetBrains/kotlin/releases/download/v$KOTLIN/kotlin-compiler-$KOTLIN.zip
while read -r sum name; do
    get "$sum" $B/jars/$name.jar $MAVEN/$X-$name-jvm/$SERIALIZATION/kotlinx-serialization-$name-jvm-$SERIALIZATION.jar
done <<'LIST'
bcfddcac76159058ba0953af05938c17111d238cd41be7191874656454d62f1a core
879eb73e46cb63253ab0fa7cca4448f5c96bca1a16ff377abcb71ebab60e0631 json
d68f6aca48c54ae400f0cecc5b359617e630078a2b36a63311c9338eed8846a5 protobuf
LIST
get 681fed549d1d2c63710f42c9eab433d642c71af778babd67035c50f8c425aaff $B/jars/okio.jar \
    $MAVEN/com/squareup/okio/okio-jvm/$OKIO/okio-jvm-$OKIO.jar
[ -d $B/kotlinc ] || unzip -q $B/kotlin.zip -d $B

[ -d $B/mihon ] || git -c advice.detachedHead=false clone -q --depth 1 --branch $VERSION https://github.com/mihonapp/mihon $B/mihon
[ "$(git -C $B/mihon describe --tags)" = $VERSION ] || { echo "$B/mihon isn't $VERSION: delete it"; exit 1; }
M=$B/mihon D=$B/mihon/domain/src/main/java C=$B/mihon/core/common/src/main/kotlin/mihon/core/common/extensions
CLASSES=$(echo $B/jars/*.jar | tr ' ' :)
bash $B/kotlinc/bin/kotlinc -nowarn -Xplugin=$B/kotlinc/lib/kotlinx-serialization-compiler-plugin.jar -cp "$CLASSES" \
    -include-runtime -d $B/judge.jar tools/mihon-backup $M/app/src/main/java/eu/kanade/tachiyomi/data/backup/{models,BackupStream.kt} \
    $D/tachiyomi/domain/{manga/model/Manga,chapter/model/Chapter,history/model/History,track/model/Track,category/model/Category}.kt \
    $D/mihon/domain/extension/model/ExtensionStore.kt $C/{JsonObject,Instant}.kt \
    "$(find $M/source-api -name UpdateStrategy.kt)"
mihon() { java -cp "$B/judge.jar:$CLASSES" MainKt "$@"; }

mihon make $B/made.tachibk
[ "${1:-}" != --keep ] || { mkdir -p "$(dirname $KEPT)"; cp $B/made.tachibk $KEPT; }
cmp <(gunzip -c < $B/made.tachibk) <(gunzip -c < $KEPT) || { echo "the kept file is another one: --keep"; exit 1; }
cargo build -q --release -p asobi-core --example copy-backup --example through-library
target/release/examples/copy-backup $B/made.tachibk $B/ours.tachibk
target/release/examples/through-library $B/made.tachibk $B/library.tachibk
target/release/examples/copy-backup --empty $B/empty.tachibk
mihon show $B/made.tachibk > $B/made.txt
mihon show $B/ours.tachibk > $B/ours.txt
mihon show $B/library.tachibk > $B/library.txt
mihon show $B/empty.tachibk > $B/empty.txt
diff $B/made.txt $B/ours.txt
# On the way through our library only this may change: a manga that was neither read nor in the library, Mihon's own settings, and the
# numbers of categories. If the invented backup is a new one, look at the difference and keep it: that is what the file is.
diff <(diff $B/made.txt $B/library.txt || true) tools/mihon-backup/through-library.diff
echo "Mihon $VERSION finds the same in our copy, $(wc -l < $B/ours.txt) lines, what it should in one from our library, and reads our empty one"
