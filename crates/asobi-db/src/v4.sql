-- Categories, as the user sorts the library into them. A manga in none has no row here.
CREATE TABLE category (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    place INTEGER NOT NULL,
    flags INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE manga_category (
    manga_id INTEGER NOT NULL REFERENCES manga (id) ON DELETE CASCADE,
    category_id INTEGER NOT NULL REFERENCES category (id) ON DELETE CASCADE,
    PRIMARY KEY (manga_id, category_id)
) WITHOUT ROWID;
CREATE INDEX manga_category_category ON manga_category (category_id);
