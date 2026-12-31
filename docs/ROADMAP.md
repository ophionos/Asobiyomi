# Roadmap

PLAN.md says why and in which order. This is the list of work. One item is one session, or a few for an L. Items that don't
need each other can be done in any order.

Status: `todo`, `doing`, `done`, `blocked`. `tools/check-docs.py` compares this table with the files.

## Stage 1: proof (done)

| Item | Title | Needs | Size | Status |
|---|---|---|---|---|
| [W101](work/W101-judge-the-proof.md) | Judge the proof | - | S | done |

## Stage 2: first usable version (0.1)

| Item | Title | Needs | Size | Status |
|---|---|---|---|---|
| [W201](work/W201-the-apps-skeleton-c-screens-on-a-rust-core.md) | The app's skeleton: C++ screens on a Rust core | W101 | L | done |
| [W202](work/W202-sqlite-on-the-switch.md) | SQLite on the Switch | W201 | M | done |
| [W203](work/W203-the-librarys-tables.md) | The library's tables | W202 | M | done |
| [W204](work/W204-source-workers.md) | Source workers | W201 | M | done |
| [W205](work/W205-the-network-client.md) | The network client | W201 | M | done |
| [W206](work/W206-extension-stores.md) | Extension stores | W203, W205 | M | done |
| [W207](work/W207-install-update-and-remove-extensions.md) | Install, update and remove extensions | W204, W206 | M | done |
| [W208](work/W208-tabs-settings-and-the-look.md) | Tabs, settings and the look | W201 | M | done |
| [W209](work/W209-browse-and-search.md) | Browse and search | W207, W208, W210 | L | done |
| [W210](work/W210-images.md) | Images | W205 | L | done |
| [W211](work/W211-the-manga-screen.md) | The manga screen | W203, W208, W210 | M | done |
| [W212](work/W212-the-paged-reader.md) | The paged reader | W210, W211 | L | done |
| [W213](work/W213-the-long-strip.md) | The long strip | W212 | M | done |
| [W214](work/W214-library-and-history.md) | Library and history | W211, W212 | M | done |
| [W215](work/W215-settings-of-a-source.md) | Settings of a source | W207, W208 | M | done |
| [W216](work/W216-harden-it-and-release-0-1.md) | Harden it, and release 0.1 | W218 | L | todo |
| [W217](work/W217-how-many-extensions-work-and-faster-unscrambling.md) | How many extensions work, and faster unscrambling | W204 | M | done |
| [W218](work/W218-the-first-run-on-a-real-switch.md) | The first run on a real Switch | W209, W213, W214, W215, W217 | M | doing |
| [W219](work/W219-crashes-little-memory-and-the-guide.md) | Crashes, little memory, and the guide | W208 | M | done |
| [W220](work/W220-a-review-before-the-first-run.md) | A review before the first run | W219 | M | done |
| [W221](work/W221-a-second-look-at-the-screens.md) | A second look at the screens | W220 | M | done |
| [W222](work/W222-the-screens-with-realistic-content.md) | The screens with realistic content | W221 | M | done |
| [W223](work/W223-tls-1.3.md) | Sites that accept only TLS 1.3 | - | S | done |
| [W224](work/W224-avif-and-pages-that-are-no-pictures.md) | AVIF, and pages that are no pictures | W210 | M | done |
| [W225](work/W225-tabs-in-the-title-bar.md) | Tabs in the title bar, and the chapter in the button | - | S | done |
| [W226](work/W226-space-on-the-sd-card.md) | How much space the pictures may take | - | S | done |
| [W227](work/W227-letters-that-showed-as-boxes.md) | Letters that showed as boxes, and newer libraries | - | M | done |

A good order: W201, W202, W204, W205, W203, W208, W210, W206, W207, W217, W209, W211, W212, W214, W213, W215, W219, W220, W221, W222, W223, W224, W225, W226, W227, W218, W216.

## Stage 3: daily use, first part (0.2)

What the owner still has to decide: [specs/version-0.2.md](specs/version-0.2.md).

| Item | Title | Needs | Size | Status |
|---|---|---|---|---|
| [W300](work/W300-refinements-of-the-screens.md) | Refinements of the screens | - | M | todo |
| [W301](work/W301-downloads-to-the-sd-card.md) | Downloads to the SD card | W310 | L | todo |
| [W302](work/W302-reading-without-a-network.md) | Reading without a network | W301 | M | todo |
| [W303](work/W303-library-updates.md) | Library updates, and the list of new chapters | - | L | todo |
| [W308](work/W308-big-lists-open-faster.md) | Big lists open faster | - | M | todo |
| [W309](work/W309-try-it-on-a-switch-and-release-0-2.md) | Try it on a Switch, and release 0.2 | W300, W301, W302, W303, W308, W310, W311 | M | todo |
| [W310](work/W310-several-pages-at-a-time.md) | Several pages at a time | - | L | doing |
| [W311](work/W311-small-things-mihon-can-do.md) | Small things that Mihon can do | - | L | todo |

A good order: W310, W308, W301, W302, W303, W311, W300, W309. What Mihon has and we don't: [specs/mihon-comparison.md](specs/mihon-comparison.md).

## Later stages

Outlines only. Write the item's file when its stage begins: what we learn before then will change it.

| Item | Title | Stage |
|---|---|---|
| W304 | Categories | 3 |
| W305 | Import and export of Mihon backups (docs/specs/backups.md) | 3 |
| W306 | Local files: CBZ and folders | 3 |
| W307 | Playing animated pages: GIF, WebP and AVIF | 3 |
| W308 | Large catalogues and manga with many chapters open faster | 3 |
| W401 | Tracking: AniList, then MyAnimeList | 4 |
| W402 | Move a manga to another source | 4 |
| W403 | Translations | 4 |
| W404 | Updates of the app itself, with a checksum | 4 |
| W405 | Outside review, and release 1.0 | 4 |
