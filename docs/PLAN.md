# Plan

Goal: a manga reader that runs entirely on the Switch, uses Mihon's extensions unchanged, and covers what most people do
in Mihon.

## Stage 1: proof (now)

Run Mihon extensions on a real Switch, from opening the file to a page image. No building for stage 2 until this passes.

The emulator run passed on 2026-12-30: all four test extensions, and flat memory over 200 pages. What is left needs the
console and live sites ([W101](work/W101-run-the-test-app-on-a-real-switch.md)).

| Check | Passes when |
|---|---|
| A plain HTML site, a Madara site and MangaDex | each reaches a page image on the live site |
| Scrambled images | the saved picture is in the right order |
| Speed | dexvm adds less than 1 s to each step (compare with the offline test) |
| Memory | flat over 200 pages, and over 30 minutes of use |
| Closing the app, and starting it again | no crash |

If it fails: try embedded Java (OpenJDK runs on the Switch in mc-nx-jvm). If that fails too, a server-based app is what
is left, and suwayomi-nx already does that well.

## Stage 2: first usable version (0.1)

Work items: [ROADMAP.md](ROADMAP.md).

- Add an extension repository; install, update and remove extensions
- Browse, search, and a reader adapted from suwayomi-nx (Apache-2.0)
- Library, history and reading progress on the SD card

## Stage 3: daily use (0.2 to 0.5)

- Downloads and offline reading
- Library updates and categories
- Import and export of Mihon backups

## Stage 4: close to Mihon (1.0)

- AniList and MyAnimeList tracking
- Moving a manga from one source to another
- Translations and in-app updates
- A review by an experienced C++ or Rust developer before release

## Left out

- Getting past Cloudflare checks, and anything else that needs a full browser. About 3 to 4 % of extensions open one.
- Updates while the app is closed
- Any built-in source or repository address
