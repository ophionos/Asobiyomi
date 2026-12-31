-- Chapters on the card, and those that wait to be fetched (#8). `state`: 0 waiting, 1 failed, 2 there.
CREATE TABLE download (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapter (id) ON DELETE CASCADE,
    state INTEGER NOT NULL DEFAULT 0,
    -- The order in the queue.
    place INTEGER NOT NULL,
    -- Under the folder for downloads. Empty until it is there.
    file TEXT NOT NULL DEFAULT '',
    bytes INTEGER NOT NULL DEFAULT 0,
    pages INTEGER NOT NULL DEFAULT 0,
    error TEXT NOT NULL DEFAULT ''
);
CREATE INDEX download_queue ON download (state, place);

-- When a chapter appeared in a manga whose others were known. 0: it was there from the start (#10).
ALTER TABLE chapter ADD COLUMN state_new_at INTEGER NOT NULL DEFAULT 0;
CREATE INDEX chapter_new ON chapter (state_new_at) WHERE state_new_at > 0;

-- For the library's filters (#11).
CREATE INDEX chapter_bookmarked ON chapter (manga_id) WHERE user_bookmark <> 0;
