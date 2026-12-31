# W203 The library's tables

Status: done · Size: M · Needs: W202 · Who: AI

## Goal

Manga, chapters, history and extensions are stored as docs/specs/library.md says.

## Do

- `crates/asobi-db`: the tables for 0.1, numbered migrations, a copy before each migration.
- Merging a source's new chapter list with the stored one.
- Queries: library with unread counts, history by day, one manga with chapters.

## Not here

- Categories, tracking, backups.

## Done when

- [x] Tests for every rule in the spec, including a chapter that moved to another address.
- [x] 5,000 manga with 100 chapters each: the library query stays under 50 ms on a PC.

## Result

Done on 2026-12-30: `crates/asobi-db`. The library of 5,000 manga with 500,000 chapters comes in 8 ms on this PC. The numbers of
chapters and unread chapters are kept in the manga's row by the database itself, not counted each time.

Choices the spec left open, now in it: an empty chapter list from a source changes nothing, because a broken site is far likelier;
history moves along when a chapter gets a new address; a library made by a newer app is refused, not renamed.

Downloaded chapters don't exist yet, so "unless it is downloaded" is for W301. The core doesn't use the library yet (W206).
