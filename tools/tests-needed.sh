#!/usr/bin/env bash
# Says which of GitHub's tests a change needs (.github/workflows/pc.yml), as lines like "core=true".
# Usage: git diff --name-only BEFORE AFTER | tools/tests-needed.sh    Without a list, or with a file it doesn't know, all are needed.
#   core      the Rust tests
#   pictures  the C++ tests of pictures and the reader's arithmetic
#   screens   the desktop app, and the walk through its screens
set -euo pipefail
core=false pictures=false screens=false some=false
while IFS= read -r file || [ -n "$file" ]; do
    [ -n "$file" ] || continue
    some=true
    case "$file" in
        # The app shows these two texts, so its build reads them.
        CREDITS.md|LICENSE) screens=true ;;
        # Checked by the quick job, which always runs, or by nobody.
        *.md|.gitignore|.github/ISSUE_TEMPLATE/*|.github/workflows/switch.yml|.github/workflows/emulator.yml|.github/workflows/release.yml) ;;
        tools/check.sh|tools/check-docs.py|tools/check-labels.py|tools/notices.py|tools/notices/*) ;;
        # Only for the Switch, the emulator, or used by hand.
        switch/*|tools/run-emulator.sh|tools/check-emulator-run.py|tools/test-proxy.py|tools/release.sh) ;;
        tools/make-button-font.py|tools/make-more-letters.py|tools/make-script-fonts.py|tools/make-long-labels.py|tools/make-testsites.py|tools/make-benchmark-files.py|tools/mihon-backup/*|vendor/*.patch) ;;
        crates/*|vendor/*|Cargo.toml|Cargo.lock|tools/fetch-fixtures.sh) core=true screens=true ;;
        app/suwayomi/*|app/text/*|app/resources/font/scripts/*) pictures=true screens=true ;;
        app/*|tests/screens/*|tools/build-desktop.sh|tools/test-desktop.sh|tools/test-screens.sh) screens=true ;;
        tools/prepare-script.sh|tools/script-wishes.sh|tools/make-awkward-sites.py|tools/make-big-site.py|tools/make-release.py|tools/make-old-library.py|tools/make-local-files.py) core=true screens=true ;;
        tools/check-prepared.py|tools/share-scripts.py) screens=true ;;
        tools/test-core.sh) core=true ;;
        tools/test-cpp.sh) pictures=true ;;
        *) core=true pictures=true screens=true ;;
    esac
done
$some || core=true pictures=true screens=true
printf 'core=%s\npictures=%s\nscreens=%s\n' $core $pictures $screens
