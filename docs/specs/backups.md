# Backups (0.3)

Goal: a Mihon backup restores here, and one made here restores in Mihon. `crates/asobi-core/src/backup.rs` reads and writes the file,
`backups.rs` beside it has the requests, and `crates/asobi-db/src/backups.rs` what happens in the library. The screens are in
`app/src/screens/backups.cpp`.

The file is a gzipped protobuf (`.tachibk`). Unzipped ones exist too, so look at the first bytes. Field numbers from Mihon 0.21.3, the
newest release, read on 2026-12-31. "Later" is in its unreleased code of the day before:

| Message | Fields |
|---|---|
| Backup | 1 manga, 2 categories, 101 sources, 104 app settings, 105 source settings, 106 extension stores |
| Manga | 1 source, 2 url, 3 title, 4 artist, 5 author, 6 description, 7 genres, 8 status, 9 cover, 13 added, 14 reading mode (old), 16 chapters, 17 categories, 18 tracking, 100 favourite, 101 chapter flags, 103 reader flags, 104 history, 105 update strategy, 107 favourite changed (seconds), 108 left out groups, 110 notes, 111 initialized, 112 memo, 113 next update. Later: 114 to 127 more details, 128 next update as a date, instead of 113 |
| Chapter | 1 url, 2 name, 3 scanlator, 4 read, 5 bookmark, 6 last page, 7 fetched, 8 uploaded, 9 number (a float), 10 order, 13 memo. Later: 14 to 25 more details, among them 15 the number as text and 16 the groups as a list |
| History | 1 url, 2 last read, 3 duration |
| Category | 1 name, 2 order, 3 id, 100 flags |
| Source | 1 name, 2 id. Later: 3 language |
| Source settings | 1 `source_` and the id, 2 entries: 1 key, 2 value (1 the name of Mihon's class for the kind, 2 the value in field 1) |
| Extension store | 1 address, 2 name, 3 badge, 4 website, 5 signing key, 6 discord, 7 legacy, 8 list address. Later: 9 icon |

## The file

- **Fields that must be there.** Mihon refuses the whole file if one is missing, even if it would be empty or 0: a manga's source and url,
  a chapter's url and name, a history entry's url and time, a category's name, a source's id, keys, and a store's address, name, website and
  signing key.
- **Left out can mean yes**: a manga without 100 is in the library, a store without 7 is a legacy one.
- An empty memo is left out. Written as an empty text, it makes the restore of that manga fail.
- Chapter 10.1 comes as 10.10000038. We make it 10.1 again, or it would not be the source's 10.1.
- The categories come after the manga: read the file twice. The first time also shows that the file is whole, before anything is changed.
- **The reading mode** (103, or 14 in old files) has other numbers than ours: `reading_mode.rs` has the table. What only Mihon has is kept in bits
  of our number that the reader doesn't use, and what only we have goes into bits that Mihon leaves alone. Field 9103 of the file is ours: it says
  that this was done. Files named `asobiyomi…` without it are from before 2027-01-01 and have our own numbers.
- What we don't know or don't keep is kept as it was (`rest`), for a manga, for a chapter, and for the file.

## Restoring

As Mihon does it (`RestoreRepositoryImpl.kt`). It adds to what is there and never takes anything away.

- Manga refer to categories by the category's **order**, not its id. A category is found here by its name, or added at the end. If the
  backup names categories for a manga, they replace the ones it has here. A new one brings its order (100) along; 0 is one too at Mihon: by title from
  Z to A. Here 0 means none, so it gets a bit that Mihon leaves alone (0x100).
- A manga in both: ours keeps its flags and notes, and its details unless only the backup has them (`initialized`). It is in the library if
  it is in either, since the earlier of the two times; 0 means that nobody knows.
- Until 2027-01-01 a restore copied Mihon's reading mode untranslated. So if ours is above 3 and the same number as the backup's, it is replaced
  by the right one: restoring the same Mihon backup once more repairs them.
- A chapter in both: read and bookmarked win, and so does the later page. One that is in the backup twice counts as one, by the same rule.
- History: the later time and the longer duration. For a chapter that isn't there: skipped.
- Hidden groups (field 108) of both are hidden. Those of a restore before version 7 of the database waited in `manga_leftovers`: the step to 7 takes
  them from there.
- Notes (field 110): ours stay, if there are any. Those of a restore before version 8 waited like the groups. A cover that the user chose is in no backup, as in Mihon.
- Links at AniList, MyAnimeList and MangaUpdates (field 18: 1 service, 2 entry, 3 or 100 the manga there, 4 url, 5 title, 6 read, 7 chapters, 8 score, 9 status,
  10 started, 11 finished, 12 private): one of ours stays, and what was read further counts if both are the same manga there. At MyAnimeList,
  Mihon's 6 is "planned" and 7 "reading again", and its score is of 10. At MangaUpdates (7) the status is the list: 0 reading, 1 planned, 2 completed, 3 dropped, 4 on hold, and a list of
  the user's own counts as reading. Who restored a backup before we knew a service gets those links by restoring it once more. Links at other services are kept as they were (`rest`).
  Nobody is told anything: the next chapter that is read does that.
- Memos are joined, ours wins.
- Names of sources go to `source`, if we have none: without them, a missing extension has only a number.
- 100 manga in one transaction. If that fails, one by one, and those that fail are named at the end.
- Stores are added unless we have one with the same address or key.
- App settings are not restored: they are Mihon's, not ours. They can hold passwords. Nothing of them is kept.
- Settings of a source go to its extension, and win over those it has, but not over a value of another kind. Without the extension
  they wait in `backup_leftovers`, and are used once when it is installed. A manga that was only seen in a list here takes the backup's flags.
- What we don't use (`rest`) goes to `manga_leftovers`, `chapter_leftovers` and `backup_leftovers`, unless there is some already. A chapter's
  is dropped when the source changes the chapter's name, number or groups.
- A restore that is cancelled keeps the parts that were done. Restoring again does the rest.

## Making one

The library, and what was read, or has hidden groups or notes, without being in it. A category's `order` is its place, counted from 0. One without an order of its own gets
that of the library. The settings of a source are those its extension
has now, or without it, those that wait. Only its own file, `source_` and the id, as in Mihon. They can hold a password for the site. The file is written as `asobiyomi.new`, read back, and then gets its name, with
the time in UTC. Both kinds are in `switch/asobiyomi/backups`.

## By itself (#31)

`automatic_backups.rs`. As in Mihon, one is made when the last one is 12 hours old, or what the user chose, and the last 4 are kept. A Switch
runs nothing in the background, so the app looks a minute after its start, and then every 10 minutes.

- Their names begin with `asobiyomi_auto_`. But a name proves nothing: `settings.json` lists the files that the app made by itself (`backups`,
  beside the user's settings, and kept when those are reset), and only those are deleted, after the new one is complete.
- An empty library gets no backup. When a damaged library was put aside, the list is emptied: the backups from before then stay for good.
- If one fails, Settings says so, and the next look tries again.

## Numbers in the settings

Android keeps a number's kind, and an extension that asks for another one fails. So the engine writes `{"int": 5}`, `{"long": 5}` or
`{"float": 0.5}` into `user_preferences`. A plain number is from version 0.2 or older: it is used, but not written into a backup.

## Testing

`crates/asobi-core/tests/backup.rs` reads an invented backup that Mihon's own code wrote. `tools/mihon-backup/run.sh` builds that code, and
lets it read what ours writes. Run it after a change of `backup.rs`, and with a new version of Mihon.

Never commit a real backup as a test file. It shows what someone reads.
