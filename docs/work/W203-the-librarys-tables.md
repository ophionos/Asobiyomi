# W203 The library's tables

Status: todo · Size: M · Needs: W202 · Who: AI

## Goal

Manga, chapters, history and extensions are stored as docs/specs/library.md says.

## Do

- `crates/asobi-db`: the tables for 0.1, numbered migrations, a copy before each migration.
- Merging a source's new chapter list with the stored one.
- Queries: library with unread counts, history by day, one manga with chapters.

## Not here

- Categories, tracking, backups.

## Done when

- [ ] Tests for every rule in the spec, including a chapter that moved to another address.
- [ ] 5,000 manga with 100 chapters each: the library query stays under 50 ms on a PC.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
