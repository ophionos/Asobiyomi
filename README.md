# Asobiyomi

A standalone manga reader for Nintendo Switch homebrew (Atmosphère), compatible with Mihon extensions. No server and no
Android needed.

*Asobiyomi* is "play-reading": *asobi* (play) + *yomi* (reading).

**Status:** stage 2, towards a first usable version. The app starts and has a first screen, but it isn't a reader yet. It works
in an emulator and hasn't run on a real Switch. [Plan](docs/PLAN.md) · [Status](docs/STATUS.md) · [Roadmap](docs/ROADMAP.md) ·
[Architecture](docs/ARCHITECTURE.md)

## How it works

| Part | What it is |
|---|---|
| Extensions | Mihon's own extension files, run by [dexvm](vendor/dexvm), a small interpreter written in Rust |
| Core | Library, downloads, updates, tracking and backups, in Rust (in progress) |
| Interface | C++ with borealis (in progress) |

## Run the tests on a PC

Needs Rust. The first command downloads four test extensions, which are not part of this repository.

```sh
tools/fetch-fixtures.sh
cargo test --release -- --nocapture --test-threads=1
```

## Try the app on a Switch

1. On GitHub, open **Actions > Switch app**, run it, and download `asobiyomi`.
2. Copy `asobiyomi.nro` to `/switch/` on the SD card.
3. Copy extension `.apk` files to `/switch/asobiyomi/extensions/`.
4. Hold **R** while starting a game to open the Homebrew Menu with full memory, then start the app. **−** opens its tests.
5. Send back `/switch/asobiyomi/log.txt`.

[docs/TESTING.md](docs/TESTING.md) explains what to check, and how to use an emulator.

## Independent project

Asobiyomi is not affiliated with Mihon, Tachiyomi, Suwayomi, Nintendo or any manga site. It includes no sources and no
manga. Only use sources you have the right to access.

Apache License 2.0. It builds on other people's work: [CREDITS.md](CREDITS.md).
