-- What a manga is in the user's list at a tracking service (#18). As in Mihon's table `manga_sync`, so that a backup fits.
CREATE TABLE manga_track (
    id INTEGER PRIMARY KEY,
    manga_id INTEGER NOT NULL REFERENCES manga (id) ON DELETE CASCADE,
    -- Mihon's number for it: 1 MyAnimeList, 2 AniList.
    service INTEGER NOT NULL,
    remote_id INTEGER NOT NULL,
    -- The number of the user's entry, where the service has one.
    remote_entry INTEGER NOT NULL DEFAULT 0,
    remote_title TEXT NOT NULL DEFAULT '',
    remote_url TEXT NOT NULL DEFAULT '',
    -- 0: nobody knows yet.
    remote_total INTEGER NOT NULL DEFAULT 0,
    -- Others don't see it in the user's list. We only keep it: a backup needs it.
    remote_private INTEGER NOT NULL DEFAULT 0,
    -- 1 reading, 2 completed, 3 on hold, 4 dropped, 5 planned, 6 reading again.
    user_status INTEGER NOT NULL DEFAULT 1,
    user_read REAL NOT NULL DEFAULT 0,
    -- Of 100. 0: none.
    user_score INTEGER NOT NULL DEFAULT 0,
    user_started_at INTEGER NOT NULL DEFAULT 0,
    user_finished_at INTEGER NOT NULL DEFAULT 0,
    -- What the service doesn't know yet: 0 nothing, 1 what was read, 2 what the user set by hand.
    state_pending INTEGER NOT NULL DEFAULT 0,
    UNIQUE (manga_id, service)
);
