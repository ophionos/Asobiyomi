-- What a backup of Mihon had and we don't keep, so that a backup made here has it again (docs/specs/backups.md).
CREATE TABLE manga_leftovers (
    manga_id INTEGER PRIMARY KEY REFERENCES manga (id) ON DELETE CASCADE,
    bytes BLOB NOT NULL
);
CREATE TABLE chapter_leftovers (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapter (id) ON DELETE CASCADE,
    bytes BLOB NOT NULL
);
CREATE TABLE backup_leftovers (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    bytes BLOB NOT NULL
);
-- They describe the chapter as it was: the number as text, or the groups as a list.
CREATE TRIGGER chapter_leftovers_grow_old AFTER UPDATE ON chapter
WHEN old.remote_name <> new.remote_name OR old.remote_number <> new.remote_number OR old.remote_scanlators <> new.remote_scanlators
BEGIN
    DELETE FROM chapter_leftovers WHERE chapter_id = new.id;
END;
