# Asobiyomi

Read `docs/PLAN.md` for the stage we are in and `docs/DECISIONS.md` before changing the design. The owner directs the work and
may not read code: explain in plain words, and say what was not tested.

- Commands: `tools/fetch-fixtures.sh`, then `cargo test --release -- --nocapture --test-threads=1`. The Switch app builds only
  on GitHub (`.github/workflows/switch.yml`), with `[nro]` in the commit message.
- Only `crates/asobi-engine` may use dexvm (D3). Changes in `vendor/` go in CREDITS.md.
- Never commit extension files, manga pages or a source repository's address.
- No code under the GPL. Copied code needs a line in CREDITS.md.
- Rust in `switch/app` must build with the nightly pinned in `switch/env.sh`.
