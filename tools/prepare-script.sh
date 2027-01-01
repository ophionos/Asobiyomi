#!/usr/bin/env bash
# Puts a script of tests/screens into the app's folder, with what its comments ask for: "# offline" cuts the invented network, "# slow"
# makes each answer take 5 seconds ("# slow 300": 300 ms), "# backup-look 300" makes an automatic backup so soon, "# update-look 300" looks so soon for new chapters, "# library 1000" fills the library ("# library 3 Title": they are called "Title 0" and so on, as at the invented sites), "# behind 2" adds every manga that was
# opened to the library and takes its two newest chapters away, "# weekly" adds them too and lets their chapters come once a week, "# nothing kept" removes the pages that other scripts
# left, "# from 0.1" puts a library of version 0.1 there, "# crashed" and "# crashed often" pretend that the last run or runs did, "# awkward" puts awkward
# content on the test site, "# local files" manga on the card ("# wide borders": one with empty borders), "# gone: path" deletes a file or folder, "# big" very much of it, "# newer" newer extensions in the store, "# login" lets one site ask for a login, "# check" lets every site ask for a check that only a real browser passes, "# only on the web" lets its chapters be for a browser only, "# release 99.1.0" an invented release of the app. "# a picture" puts one where saved ones are. "# two groups" says that two groups made the chapters, each every other one. "# mihon backup" puts the invented one from Mihon there as the only backup. Used by test-screens.sh and run-emulator.sh.
# Usage: tools/prepare-script.sh script folder
set -euo pipefail
cd "$(dirname "$0")/.."
cp "$1" "$2/script"
for how in offline slow backup-look update-look; do
    # With "# slow 300" each answer takes so many milliseconds.
    if grep -q "^# $how" "$1"; then sed -n "s/^# $how *//p" "$1" > "$2/test-sites/$how"; else rm -f "$2/test-sites/$how"; fi
done
# Lists of manga that were kept from another script would hide what the site answers now.
if grep -qE '^# (slow|offline|awkward|big)' "$1" && [ -d "$2/cache/pages" ]; then
    { grep -rlZ '^{"at":' "$2/cache/pages" || true; } | xargs -0r rm -f
fi
if grep -q '^# login' "$1"; then touch "$2/test-sites/login"; else rm -f "$2/test-sites/login"; fi
if grep -q '^# check' "$1"; then touch "$2/test-sites/check"; else rm -f "$2/test-sites/check"; fi
if grep -q '^# chromium' "$1"; then
    mkdir -p "$2/test-sites/chromium-nx" && touch "$2/test-sites/chromium-nx/chromium-full.ext4"
    printf 'x\0-w @chromium-full.ext4 =profile.ext4 chromium https://www.start.example/\0' > "$2/test-sites/chromium-nx/chromium-nx.nro"
else
    rm -rf "$2/test-sites/chromium-nx"
fi
if grep -q '^# only on the web' "$1"; then touch "$2/test-sites/only-web"; else rm -f "$2/test-sites/only-web"; fi
if grep -q '^# from 0.1' "$1"; then tools/make-old-library.py "$2"; fi
if grep -q '^# two groups' "$1"; then
    python3 -c 'import sqlite3, sys; db = sqlite3.connect(sys.argv[1], isolation_level=None)
db.execute("UPDATE chapter SET remote_scanlators = iif(remote_order % 2, ?, ?)", ("An Invented Group", "Second Group With a Longer Name"))' "$2/library.db"
fi
if grep -q '^# nothing kept' "$1"; then rm -rf "$2/cache/pages"; fi
if grep -q '^# awkward' "$1"; then python3 tools/make-awkward-sites.py "$2/test-sites" ${ASOBI_PAGES:+"$ASOBI_PAGES"}; fi
if grep -q '^# local files' "$1"; then python3 tools/make-local-files.py "$2/local"; fi
if grep -q '^# wide borders' "$1"; then python3 tools/make-local-files.py "$2/local" borders; fi
gone="$(sed -n 's/^# gone: //p' "$1")"
[ -z "$gone" ] || rm -r "${2:?}/$gone"
if grep -q '^# big' "$1"; then python3 tools/make-big-site.py "$2/test-sites"; fi
version="$(sed -n 's/^# release //p' "$1")"
[ -z "$version" ] || python3 tools/make-release.py "$2/test-sites" "$version"
if grep -q '^# newer' "$1"; then
    sed -i -E 's/"code":[0-9]+/"code":999999999/g' "$2/test-sites/index.min.json"
fi
if grep -q '^# a picture$' "$1"; then mkdir -p "$2/pictures" && cp app/suwayomi/tests/images/alpha-p1.jpg "$2/pictures/Mine.jpg"; fi
# The only one: the app makes one by itself after a minute, and the emulator is slow enough for that.
if grep -q '^# mihon backup$' "$1"; then rm -rf "$2/backups" && mkdir -p "$2/backups" && cp crates/asobi-core/tests/backup/mihon.tachibk "$2/backups/"; fi
if grep -q '^# crashed$' "$1"; then echo "an invented report" > "$2/crash.txt"; fi
if grep -q '^# crashed often' "$1"; then echo 2 > "$2/running"; fi
count="$(sed -n 's/^# library //p' "$1")"
[ -z "$count" ] || cargo run -q --release --locked -p asobi-core --example fill-library -- "$2/library.db" $count 2>/dev/null
count="$(sed -n 's/^# behind //p' "$1")"
[ -z "$count" ] || cargo run -q --release --locked -p asobi-core --example fall-behind -- "$2/library.db" "$count" 2>/dev/null
if grep -q '^# weekly' "$1"; then cargo run -q --release --locked -p asobi-core --example weekly -- "$2/library.db" 2>/dev/null; fi
