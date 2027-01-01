# Library database

SQLite, one file: `sdmc:/switch/asobiyomi/library.db`. The columns follow Mihon's own database (its `.sq` files, read on
2026-12-30), so that a backup fits without guessing.

## Rules

- A manga is identified by `(source_id, remote_url)`, a chapter by `(manga_id, remote_url)`. Both come from the extension and
  are stored exactly as given. Never build, trim or decode them.
- `remote_memo` is the extension's private data (JSON). Newer extensions fail without it: store it, and hand it back on every
  call.
- `remote_` columns come from the source and are overwritten by a refresh. `user_` columns belong to the reader and never are.
  `state_` columns are bookkeeping.
- Times are milliseconds since 1970. A manga is in the library when `user_favorite_at` is set.

## Tables

A number in brackets, or "step", is the step of the database that added something (`crates/asobi-db/src/v2.sql` and so on). Without one it was there from the start.

| Table | Columns |
|---|---|
| `manga` | `id`, `source_id`, `remote_url`, `remote_title`, `remote_author`, `remote_artist`, `remote_description`, `remote_genre`, `remote_status`, `remote_cover`, `remote_update_strategy`, `remote_memo`, `user_favorite_at`, `user_reader_flags`, `user_chapter_flags`, `state_initialized`, `state_chapters`, `state_unread`, `state_asked_at` (2), `state_hidden` (7: how many chapters are by hidden groups; `state_chapters` and `state_unread` count the others), `user_notes` and `user_cover` (8: a file in `own-covers`, or empty) |
| `chapter` | `id`, `manga_id`, `remote_url`, `remote_name`, `remote_scanlators`, `remote_number`, `remote_date_upload`, `remote_order`, `remote_memo`, `user_read`, `user_bookmark`, `user_last_page_read`, `state_date_fetch`, `state_new_at` (3: when it was found as a new one, until the list of new chapters is emptied), `state_hidden` (7) |
| `hidden_group` | step 7: `manga_id`, `name`: groups whose chapters the user doesn't want to see ([why so](../decisions/2027-01-01-hidden-groups.md)). Triggers keep `state_hidden` |
| `download` | step 3: `chapter_id`, `state` (0 waits, 1 failed, 2 on the card), `place` (order), `file`, `bytes`, `pages`, `error` (JSON) |
| `category` | step 4: `id`, `name`, `place` (the user's order), `flags` (Mihon's numbers for its own order, `sorting.rs`; 0: none) |
| `manga_category` | step 4: `manga_id`, `category_id`. A manga in no category has no row; Mihon has a category 0 for those, we don't store one |
| `manga_leftovers`, `chapter_leftovers`, `backup_leftovers` | step 5: what a backup had and we don't use, as it was in the file (docs/specs/backups.md) |
| `history` | `id`, `manga_id`, `chapter_id` (unique), `read_at`, `read_duration` |
| `source` | `id`, `name`, `language`: names for sources whose extension is gone |
| `extension_store` | `index_url`, `name`, `badge_label`, `signing_key`, `contact_website`, `contact_discord`, `is_legacy`, `extension_list_url`, `icon_url` |
| `extension` | ours: `package`, `name`, `version_code`, `version_name`, `lib_version`, `store_url`, `signing_key`, `file`, `sources` (JSON), `user_preferences` (JSON) |
| `manga_track` | step 6: a manga in the user's list at a tracking service (docs/specs/tracking.md). `manga_id`, `service` (1 MyAnimeList, 2 AniList, 7 MangaUpdates, as in Mihon), `remote_id`, `remote_entry`, `remote_title`, `remote_url`, `remote_total`, `remote_private`, `user_status`, `user_read`, `user_score` (of 100), `user_started_at`, `user_finished_at`, `state_pending` |

Mihon has more `remote_` columns (rating, banner,
links and others). Add them when a screen shows them; until then a backup import keeps what we can't store in
`backup_leftovers`, so an export gives it back.

## When a source's chapter list changes

Match by `remote_url`. A known chapter keeps every `user_` column. A new one gets `state_date_fetch` = now. A missing one is
deleted unless it is downloaded. If a deleted chapter comes back under another address with the same number, copy `user_read`
and `user_bookmark` (Mihon does this too), and move its history and its download. An empty list changes nothing: it is far more often a broken site
than a manga that lost every chapter.

## When a manga moves to another source

`crates/asobi-db/src/moving.rs`. Both manga keep their rows; only what the user did is copied, and the old one leaves the library. Chapters are matched
by number, and by name if neither has one. All versions of a chapter become read, but only one gets the page and the history: in a
language the user reads, and from the same group if it is there. Hidden groups are hidden there too, and get the page only if nobody else made the chapter. A number that the old source didn't have is read if the ones around it are
([why](../decisions/2026-12-31-what-is-read-after-a-move.md)).

Notes and own cover go along. If the new one was in the library already, its own notes stay below them, and so does its cover.

## Safety

Migrations are numbered, run in one transaction, and are tested from every earlier version. Before one runs, the file is
copied to `library.db.bak`. A damaged database is renamed, never deleted, and the app says so. One made by a newer app is left alone, and the app says that.
How it survives a crash: D21.
