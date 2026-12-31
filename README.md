<img src="app/icon/asobiyomi.svg" alt="The logo: the Japanese letter a, with a D-pad for its cross, in a yellow ring" width="128">

# Asobiyomi

A standalone manga reader for Nintendo Switch homebrew (Atmosphère), compatible with Mihon extensions. No server and no
Android needed.

*Asobiyomi* is "play-reading": *asobi* (play) + *yomi* (reading).

**Status:** all parts of version 0.1 are there: stores, extensions, browsing, library, history and a reader. It works in an emulator
and on a Linux PC, and hasn't run on a real Switch yet. [User guide](docs/GUIDE.md) · [Plan](docs/PLAN.md) · [Status](docs/STATUS.md) · [Roadmap](docs/ROADMAP.md) ·
[Architecture](docs/ARCHITECTURE.md)

## How it works

| Part | What it is |
|---|---|
| Extensions | Mihon's own extension files, run by [dexvm](vendor/dexvm), a small interpreter written in Rust |
| Core | Library, stores, network and settings, in Rust. Later: downloads, updates, tracking and backups |
| Interface | C++ with borealis |

## Run the tests on a PC

Needs Rust. The first command downloads four test extensions, which are not part of this repository.

```sh
tools/fetch-fixtures.sh
cargo test --release -- --nocapture --test-threads=1
```

## Try the app on a Switch

1. On GitHub, open **Actions > Switch app**, run it, and download `asobiyomi`.
2. Copy `asobiyomi.nro` to `/switch/` on the SD card.
3. Hold **R** while starting a game to open the Homebrew Menu with full memory, then start the app. **Settings > Version** opens its
   tests.
4. Send back `/switch/asobiyomi/log.txt`.

[docs/TESTING.md](docs/TESTING.md) explains what to check, and how to use an emulator.

## Independent project

Asobiyomi is not affiliated with Mihon, Tachiyomi, Suwayomi, Nintendo or any manga site. It includes no sources and no
manga. Only use sources you have the right to access.

Apache License 2.0. It builds on other people's work: [CREDITS.md](CREDITS.md).
