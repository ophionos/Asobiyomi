# Plan

Goal: a manga reader that runs entirely on the Switch, uses Mihon's extensions unchanged, and covers what most people do
in Mihon.

## Stage 1: proof (done, 2026-12-30)

Mihon extensions run on the Switch's system, from opening the file to a page image, in an emulator. See
[W101](work/W101-judge-the-proof.md).

## Stage 2: first usable version (0.1)

Work items: [ROADMAP.md](ROADMAP.md). All of it is built and tested on a PC and in the emulator. 0.1 is also the first run on a
real Switch (D15).

**0.1 means:** someone can use it to read manga every day, with a network, without help from us. In detail:

- Add an extension store; install, update and remove extensions, with their signatures checked
- Browse, filter and search one source or all of them
- Read page by page or as a long strip, with zoom, and with the console held sideways
- Library, history and reading progress on the SD card
- The settings that each source offers
- English, ready for more languages

**Not in 0.1:** downloads and reading without a network, automatic library updates, categories, Mihon backups, tracking.

### Needs a console

Nothing before 0.1 proves these. Until then each has a stand-in, so that surprises stay small.

| Unproven until W218 | Stand-in until then |
|---|---|
| Speed of extensions: under 1 s added to each step | Times on a PC, compared between versions |
| Smooth page turns and scrolling | The log shows that no frame waits for slow work |
| The real memory limit | Fixed budgets well below it (ARCHITECTURE.md) |
| The SD card: speed, and power loss while writing | Killing the app at random in the emulator |
| Network, HTTPS and sleep | Live sites in the emulator (W205); sleep has none |
| Touch, docking, starting from the Album | None |

If the console shows that dexvm is too slow or runs out of memory: first make the slow parts native, then try embedded Java. Only
the engine would change (D3).

## Stage 3: daily use (0.2 to 0.5)

- 0.2: as fast as Mihon, downloads and offline reading, library updates, and the small things Mihon users expect
  ([what is still open](specs/version-0.2.md), [the comparison](specs/mihon-comparison.md))
- 0.3: categories, and import and export of Mihon backups
- After that: local files, animated pages

## Stage 4: close to Mihon (1.0)

- AniList and MyAnimeList tracking
- Moving a manga from one source to another
- Translations and in-app updates
- A review by an experienced C++ or Rust developer before release

## Left out

- Getting past Cloudflare checks, logging in "via WebView" (seen by the owner in W218), and anything else that needs a full browser. About 3 to 4 % of extensions open one.
- Updates while the app is closed
- Any built-in source or repository address
