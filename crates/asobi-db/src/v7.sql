-- The groups whose chapters the user doesn't want to see, for each manga (#100). As in Mihon's table `excluded_scanlators`: the whole
-- text of `remote_scanlators` counts, also when it names several groups.
CREATE TABLE hidden_group (
    manga_id INTEGER NOT NULL REFERENCES manga (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY (manga_id, name)
) WITHOUT ROWID;

-- Whether a chapter is by one of them, and how many are. `state_chapters` and `state_unread` count only the others.
ALTER TABLE chapter ADD COLUMN state_hidden INTEGER NOT NULL DEFAULT 0;
ALTER TABLE manga ADD COLUMN state_hidden INTEGER NOT NULL DEFAULT 0;

CREATE TRIGGER group_hidden AFTER INSERT ON hidden_group BEGIN
    UPDATE chapter SET state_hidden = 1 WHERE manga_id = new.manga_id AND remote_scanlators = new.name;
END;
CREATE TRIGGER group_shown AFTER DELETE ON hidden_group BEGIN
    UPDATE chapter SET state_hidden = 0 WHERE manga_id = old.manga_id AND remote_scanlators = old.name;
END;
CREATE TRIGGER chapter_added_hidden AFTER INSERT ON chapter
WHEN EXISTS (SELECT 1 FROM hidden_group WHERE manga_id = new.manga_id AND name = new.remote_scanlators) BEGIN
    UPDATE chapter SET state_hidden = 1 WHERE id = new.id;
END;
CREATE TRIGGER chapter_changes_group AFTER UPDATE OF remote_scanlators ON chapter WHEN old.remote_scanlators <> new.remote_scanlators BEGIN
    UPDATE chapter SET state_hidden = EXISTS (SELECT 1 FROM hidden_group WHERE manga_id = new.manga_id AND name = new.remote_scanlators)
    WHERE id = new.id;
END;

-- `chapter_added` counts each one as shown, and this one corrects it.
CREATE TRIGGER chapter_hidden AFTER UPDATE OF state_hidden ON chapter WHEN old.state_hidden <> new.state_hidden BEGIN
    UPDATE manga SET state_hidden = state_hidden + new.state_hidden - old.state_hidden,
        state_chapters = state_chapters + old.state_hidden - new.state_hidden,
        state_unread = state_unread + (old.state_hidden - new.state_hidden) * (NOT new.user_read)
    WHERE id = new.manga_id;
END;
DROP TRIGGER chapter_removed;
CREATE TRIGGER chapter_removed AFTER DELETE ON chapter BEGIN
    UPDATE manga SET state_hidden = state_hidden - old.state_hidden, state_chapters = state_chapters - (NOT old.state_hidden),
        state_unread = state_unread - (NOT old.user_read AND NOT old.state_hidden)
    WHERE id = old.manga_id;
END;
DROP TRIGGER chapter_read;
CREATE TRIGGER chapter_read AFTER UPDATE OF user_read ON chapter WHEN old.user_read <> new.user_read AND NOT new.state_hidden BEGIN
    UPDATE manga SET state_unread = state_unread + old.user_read - new.user_read WHERE id = new.manga_id;
END;
