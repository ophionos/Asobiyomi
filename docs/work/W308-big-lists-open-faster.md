# W308 Big lists open faster

Status: todo · Size: M · Needs: - · Who: AI, the owner times it on the console

## Goal

A source with a very long list, and a manga with very many chapters, open noticeably faster than in 0.1 (the owner, W218).

## Do

- First measure. Write to the log how long each step takes: the network, the extension, the database, the screen. Without this we guess.
- Keep what sites answered on the card, as Mihon does, so that a second visit needs no download. Today it is lost when the extension
  closes.
- `SourceScreen::show`: look up known manga in a set, not by going through the list for each.
- Don't ask the site at each visit to a manga (`MangaScreen::load`). Mihon asks only when details or chapters are missing, or when told.
  Ours keeps the extension busy, so the first page waits for it. Proposal: ask if the last time was more than a day ago, or on Refresh.
- A list that was open before shows at once from the library, and is brought up to date behind it, if the measurement says it helps.
- Hand a very long list to the screen in parts, if the measurement says it helps.

## Not here

- Less memory for such lists: done in 0.1 (D37).

## Done when

- [ ] The log shows the time of each step, and this file has a table from the console: before and after.
- [ ] A PC test with 18,000 manga in one list and one with 5,000 chapters keep the interface from waiting more than 50 ms.
- [ ] A test opens a manga twice and then a page: the second visit asks the site for nothing but the page.
- [ ] A second visit to the same list asks the site only if its answer is too old. A test counts the requests.

## Good to know

Measured on a PC on 2026-12-31, on version `756f2c6`. A console is several times slower, and its card slower still.

| Step | 1,000 | 18,000 | 100,000 |
|---|---|---|---|
| Database, a source's list | 3 ms | 55 ms | 341 ms |
| Screen, looking for manga that come twice | 0.1 ms | 34 ms | 1,059 ms |

| Step | 1,000 chapters | 5,000 | 20,000 |
|---|---|---|---|
| Database, new chapters | 4 ms | 18 ms | 76 ms |
| Database, reading them | 1 ms | 5 ms | 20 ms |
| Finding the next chapter | under 0.1 ms | under 0.1 ms | 0.2 ms |

- So the database is probably not what takes long. The network and the extension's own work were not measured.
- Mihon does not split its questions to the database here either. It takes a list page by page from the extension
  (`SourcePagingSource.kt`), as we do. If an extension sends everything as one page, Mihon gets it all at once too.
- Mihon keeps up to 5 MB of answers on disk (`NetworkHelper.kt`). dexvm keeps 8 MB in memory for each extension (`http_cache.rs`), and
  loses them when the extension closes. An answer larger than the limit is not kept by either.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
