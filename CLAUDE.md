# Asobiyomi

A manga reader for Nintendo Switch homebrew that runs Mihon extensions. The owner directs the work and may not read code: explain
in plain words, and say what was not tested.

## Every session

1. Read `docs/STATUS.md`, then the work item you were given in `docs/work/`. Read `docs/ARCHITECTURE.md` before touching how the
   parts fit together, and `docs/DECISIONS.md` before changing one of them.
2. Set the item to `doing` in its file and in `docs/ROADMAP.md`. Do that one item. If it grows, finish at a point where the tests
   pass, and put the rest in a new item.
3. Test it the way the item says. Something only the console can show goes under "not proven yet" in STATUS.md.
4. Fill in the item's Result, tick its boxes, update STATUS.md and ROADMAP.md, add a decision if you made one, and run
   `tools/check-docs.py`.
5. Work on a branch. The owner decides what goes into `main`.

## Rules

- Commands: `tools/fetch-fixtures.sh`, then `cargo test --release -- --nocapture --test-threads=1`. The Switch app
  builds with `switch/build-in-docker.sh`, or on GitHub with `[nro]` in the commit message. `tools/run-emulator.sh`, or
  `[emulator]` on GitHub, runs it in an emulator (docs/TESTING.md).
- Only `crates/asobi-engine` may use dexvm (D3). Changes in `vendor/` go in CREDITS.md.
- Never commit extension files, manga pages or a source repository's address.
- No text for the user in code: labels live in JSON files (docs/specs/languages.md).
- No code under the GPL. Copied code needs a line in CREDITS.md.
- Rust in `switch/core` and what it uses must build with the nightly pinned in `switch/env.sh`.
