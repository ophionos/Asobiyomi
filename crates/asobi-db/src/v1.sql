-- docs/specs/library.md explains the names.
CREATE TABLE manga (
    id INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL,
    remote_url TEXT NOT NULL,
    remote_title TEXT NOT NULL,
    remote_author TEXT NOT NULL DEFAULT '',
    remote_artist TEXT NOT NULL DEFAULT '',
    remote_description TEXT NOT NULL DEFAULT '',
    remote_genre TEXT NOT NULL DEFAULT '',
    remote_status INTEGER NOT NULL DEFAULT 0,
    remote_cover TEXT NOT NULL DEFAULT '',
    remote_update_strategy TEXT NOT NULL DEFAULT 'ALWAYS_UPDATE',
    remote_memo TEXT,
    user_favorite_at INTEGER,
    user_reader_flags INTEGER NOT NULL DEFAULT 0,
    user_chapter_flags INTEGER NOT NULL DEFAULT 0,
    state_initialized INTEGER NOT NULL DEFAULT 0,
    -- Kept by the triggers below: counting 500,000 chapters for each look at the library would be too slow.
    state_chapters INTEGER NOT NULL DEFAULT 0,
    state_unread INTEGER NOT NULL DEFAULT 0,
    UNIQUE (source_id, remote_url)
);
CREATE INDEX manga_in_library ON manga (user_favorite_at) WHERE user_favorite_at IS NOT NULL;

CREATE TABLE chapter (
    id INTEGER PRIMARY KEY,
    manga_id INTEGER NOT NULL REFERENCES manga (id) ON DELETE CASCADE,
    remote_url TEXT NOT NULL,
    remote_name TEXT NOT NULL,
    remote_scanlators TEXT NOT NULL DEFAULT '',
    remote_number REAL NOT NULL DEFAULT -1,
    remote_date_upload INTEGER NOT NULL DEFAULT 0,
    remote_order INTEGER NOT NULL DEFAULT 0,
    remote_memo TEXT,
    user_read INTEGER NOT NULL DEFAULT 0,
    user_bookmark INTEGER NOT NULL DEFAULT 0,
    user_last_page_read INTEGER NOT NULL DEFAULT 0,
    state_date_fetch INTEGER NOT NULL DEFAULT 0,
    UNIQUE (manga_id, remote_url)
);

CREATE TRIGGER chapter_added AFTER INSERT ON chapter BEGIN
    UPDATE manga SET state_chapters = state_chapters + 1, state_unread = state_unread + (NOT new.user_read)
    WHERE id = new.manga_id;
END;
CREATE TRIGGER chapter_removed AFTER DELETE ON chapter BEGIN
    UPDATE manga SET state_chapters = state_chapters - 1, state_unread = state_unread - (NOT old.user_read)
    WHERE id = old.manga_id;
END;
CREATE TRIGGER chapter_read AFTER UPDATE OF user_read ON chapter WHEN old.user_read <> new.user_read BEGIN
    UPDATE manga SET state_unread = state_unread + old.user_read - new.user_read WHERE id = new.manga_id;
END;

CREATE TABLE history (
    id INTEGER PRIMARY KEY,
    manga_id INTEGER NOT NULL REFERENCES manga (id) ON DELETE CASCADE,
    chapter_id INTEGER NOT NULL UNIQUE REFERENCES chapter (id) ON DELETE CASCADE,
    read_at INTEGER NOT NULL,
    read_duration INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX history_of_manga ON history (manga_id, read_at);
CREATE INDEX history_by_time ON history (read_at);

CREATE TABLE source (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    language TEXT NOT NULL
);

CREATE TABLE extension_store (
    index_url TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    badge_label TEXT NOT NULL DEFAULT '',
    signing_key TEXT NOT NULL DEFAULT '',
    contact_website TEXT NOT NULL DEFAULT '',
    contact_discord TEXT NOT NULL DEFAULT '',
    is_legacy INTEGER NOT NULL DEFAULT 0,
    extension_list_url TEXT NOT NULL DEFAULT '',
    icon_url TEXT NOT NULL DEFAULT ''
);

CREATE TABLE extension (
    package TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    version_code INTEGER NOT NULL,
    version_name TEXT NOT NULL,
    lib_version TEXT NOT NULL DEFAULT '',
    store_url TEXT NOT NULL DEFAULT '',
    signing_key TEXT NOT NULL,
    file TEXT NOT NULL,
    -- The sources in it as JSON, so that the list needs no extension to be opened.
    sources TEXT NOT NULL DEFAULT '[]',
    -- What the user changed in its settings, as JSON (W215).
    user_preferences TEXT NOT NULL DEFAULT '{}'
);
