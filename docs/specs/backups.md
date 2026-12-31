# Backups (0.3)

Goal: a Mihon backup restores here, and one made here restores in Mihon. The file is a gzipped protobuf (`.tachibk`). Unzipped
ones exist too, so look at the first bytes. Field numbers from Mihon's code, 2026-12-30:

| Message | Fields |
|---|---|
| Backup | 1 manga, 2 categories, 101 sources, 104 app settings, 105 source settings, 106 extension stores |
| Manga | 1 source, 2 url, 3 title, 4 artist, 5 author, 6 description, 7 genres, 8 status, 9 cover, 13 added, 16 chapters, 17 categories, 18 tracking, 100 favourite, 101 chapter flags, 103 reader flags, 104 history, 105 update strategy, 107 favourite changed, 108 excluded scanlators, 110 notes, 111 initialized, 112 memo, 114 other titles, 115 to 128 newer details (seen in unreleased code on 2026-12-31) |
| Chapter | 1 url, 2 name, 3 scanlator, 4 read, 5 bookmark, 6 last page, 7 fetched, 8 uploaded, 9 number, 10 order, 13 memo, 14 to 25 newer details |
| History | 1 url, 2 last read, 3 duration |
| Category | 1 name, 2 order, 3 id, 100 flags |
| Source | 1 name, 2 id, 3 language |

Rules:

- Manga refer to categories by the category's **order**, not its id.
- Restoring adds to what is there. For a chapter in both, read and bookmarked win, and so does the later page.
- Unknown fields are kept and written back.
- App settings are not restored: they are Mihon's, not ours.
- Never commit a real backup as a test file. It shows what someone reads.

Before starting issue #15, check these numbers against the Mihon version of that day.
