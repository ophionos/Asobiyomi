<img src="app/icon/asobiyomi.svg" alt="The logo: the Japanese letter a, with a D-pad for its cross, in a yellow ring" width="128">

# Asobiyomi

Read manga on your Nintendo Switch, with the same extensions that Mihon uses on Android. Asobiyomi is a homebrew app for consoles with
Atmosphère. It runs entirely on the Switch: you need no server, no PC and no Android phone.

**[Download](https://github.com/ophionos/Asobiyomi/releases/latest)** · **[User guide](docs/GUIDE.md)** ·
**[Report a problem](https://github.com/ophionos/Asobiyomi/issues/new/choose)**

The name means "play-reading": *asobi* (play) + *yomi* (reading).

## What you can do with it

- **Find manga:** install Mihon extensions, browse their sources, or search all of them at once.
- **Read your way:** single pages, two side by side, or a long strip for webtoons. Use the buttons or the touch screen, and turn
  the console on its side for tall pages.
- **Keep a library:** sort it into categories, filter it, and check for new chapters.
- **Read offline:** download chapters, or open your own CBZ, CBR, CB7 and EPUB files (EPUB with pictures, not novels).
- **Bring your library from Mihon:** backups work in both directions.
- **Keep your lists up to date:** AniList, MyAnimeList and MangaUpdates.

Asobiyomi comes without manga, sources or store addresses. You add an extension store yourself.

## Install

You need a Switch that runs homebrew with Atmosphère.

1. Download `asobiyomi-….zip` from the [latest release](https://github.com/ophionos/Asobiyomi/releases/latest), and unpack it onto the SD card.
   The app is then `/switch/asobiyomi.nro`.
2. Hold **R** while you start any game. This opens the Homebrew Menu with all of the console's memory.
3. Start Asobiyomi there.

It also starts from the Album, but gets little memory there and may close by itself.

**Did you have a test version from before 0.2?** Copy the folder `/switch/asobiyomi` to a PC first. Your library is in it.

## First steps

1. Open **Extensions**, press **−**, choose **Stores**, then press **X** and type the address of an extension store that you trust.
2. Back in **Extensions**, press **A** on an extension to install it.
3. Open **Browse**, choose a source and a manga, and start reading. **X** on a manga's page adds it to your library.

The bar at the bottom of the screen always shows what the buttons do. The [user guide](docs/GUIDE.md) explains everything else.

## How far along it is

Version 0.3 is an early version. The app has been used on a real Switch in handheld mode. A good part of
[our checklist](https://github.com/ophionos/Asobiyomi/issues/13) was tried there informally, and the only trouble was with opening web pages in the
console's own browser. Chromium NX takes its place since 0.3. It opened a page on that Switch, but nobody has tried a login with it there. The boxes on that list are for the formal round before 1.0, so many are still empty. Automatic tests also run on a PC and in an emulator.

It hasn't been tried on a TV yet, or on many different consoles. If you use it on yours, [tell us how it went](https://github.com/ophionos/Asobiyomi/issues/13),
also when everything worked.

Good to know before you start:

- Sites behind a Cloudflare check don't work, and some sources that need a login in a browser don't either. About 3 to 4 % of extensions open a
  browser for one of these. Asobiyomi opens such pages on your phone, or in [Chromium NX](docs/GUIDE.md#chromium-nx), a browser
  that you install yourself.
- New chapters are checked and downloaded only while the app is open. The Switch doesn't allow more.
- The app is in English only for now. [Translations](https://github.com/ophionos/Asobiyomi/issues/20) are planned for 1.0.

## When something goes wrong

The guide has a [list of common problems](docs/GUIDE.md#when-something-goes-wrong). If yours isn't there,
[report it](https://github.com/ophionos/Asobiyomi/issues/new/choose) and add the file `/switch/asobiyomi/log.txt`.

Everyone can read a report, and the log names the extensions and manga you opened. Take out what you don't want to show.

## For developers

Mihon's own extension files run in [dexvm](vendor/dexvm), a small interpreter written in Rust. The library, network, downloads and everything
else behind the screens are in Rust too. The interface is C++ with borealis.

To run the tests on a PC you need Rust. The first command downloads four test extensions, which are not part of this repository.

```sh
tools/fetch-fixtures.sh
tools/test-core.sh
```

[Architecture](docs/ARCHITECTURE.md) · [Decisions](docs/DECISIONS.md) · [Testing](docs/TESTING.md) ·
[Compared with Mihon](docs/specs/mihon-comparison.md) · [What comes when](https://github.com/ophionos/Asobiyomi/milestones)

## Independent project

Asobiyomi is not affiliated with Mihon, Tachiyomi, Suwayomi, Nintendo or any manga site. It includes no sources and no
manga. Only use sources you have the right to access.

Apache License 2.0. It builds on other people's work: [CREDITS.md](CREDITS.md).
