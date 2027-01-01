<img src="app/icon/asobiyomi.svg" alt="The logo: the Japanese letter a, with a D-pad for its cross, in a yellow ring" width="128">

# Asobiyomi

A standalone manga reader for Nintendo Switch homebrew (Atmosphère), compatible with Mihon extensions. No server and no
Android needed.

*Asobiyomi* is "play-reading": *asobi* (play) + *yomi* (reading).

**Status:** 0.2 is the first release, and an early one. It has stores, extensions, browsing, library, categories, reader, downloads, checks for new
chapters, tracking, moving between sources, backups that fit Mihon's, and your own files. It is tested in an emulator and on a Linux PC. One person has
used it on a real Switch so far, in the hand and not on a TV. [A list of checks](https://github.com/ophionos/Asobiyomi/issues/13) says what nobody has
tried on a console yet: reports from other consoles help most on the way to 1.0.

[User guide](docs/GUIDE.md) · [What comes when](https://github.com/ophionos/Asobiyomi/milestones) ·
[Issues](https://github.com/ophionos/Asobiyomi/issues) · [Architecture](docs/ARCHITECTURE.md) · [Decisions](docs/DECISIONS.md) ·
[Compared with Mihon](docs/specs/mihon-comparison.md)

## What it aims at

A reader that runs entirely on the Switch, uses Mihon's extensions unchanged, and covers what most people do in Mihon.

Left out on purpose:

- Getting past Cloudflare checks. About 3 to 4 % of extensions open a browser, for that or for a login. A trial in **Settings > Developer**
  opens such pages in Chromium NX, a browser that you install yourself, or on a phone.
- Updates while the app is closed. The Switch doesn't allow it.
- Any built-in source or store address.

## How it works

| Part | What it is |
|---|---|
| Extensions | Mihon's own extension files, run by [dexvm](vendor/dexvm), a small interpreter written in Rust |
| Core | Library, stores, network, downloads, tracking, backups and settings, in Rust |
| Interface | C++ with borealis |

## Run the tests on a PC

Needs Rust. The first command downloads four test extensions, which are not part of this repository.

```sh
tools/fetch-fixtures.sh
tools/test-core.sh
```

## Try the app on a Switch

1. Download the zip from the [releases](https://github.com/ophionos/Asobiyomi/releases), and unpack it onto the SD card. The app is `/switch/asobiyomi.nro`.
2. Was there an older one? Copy the folder `/switch/asobiyomi` to a PC first: your library is in it.
3. Hold **R** while starting a game to open the Homebrew Menu with full memory, then start the app. **Settings > Developer > Benchmarks and tests**
   measures how it runs there.
4. Something fails? [Report it](https://github.com/ophionos/Asobiyomi/issues/new/choose) with `/switch/asobiyomi/log.txt`. It names the
   extensions and manga you opened, and everyone can read a report: take out what you don't want to show.

[docs/TESTING.md](docs/TESTING.md) explains what to check, and how to use an emulator.

## Independent project

Asobiyomi is not affiliated with Mihon, Tachiyomi, Suwayomi, Nintendo or any manga site. It includes no sources and no
manga. Only use sources you have the right to access.

Apache License 2.0. It builds on other people's work: [CREDITS.md](CREDITS.md).
