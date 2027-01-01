-- What the user writes about a manga, and the picture they chose as its cover: a file's name in `own-covers` (#109). Empty: none.
ALTER TABLE manga ADD COLUMN user_notes TEXT NOT NULL DEFAULT '';
ALTER TABLE manga ADD COLUMN user_cover TEXT NOT NULL DEFAULT '';
