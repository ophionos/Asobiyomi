-- When the source was last asked about the manga, so that it isn't asked at each visit (#7).
ALTER TABLE manga ADD COLUMN state_asked_at INTEGER NOT NULL DEFAULT 0;
