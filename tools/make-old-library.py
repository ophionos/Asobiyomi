#!/usr/bin/env python3
"""Puts a library as version 0.1 left it into the app's folder: 30 manga with 20 chapters each, half of them read.
Usage: tools/make-old-library.py folder"""
import json
import pathlib
import sqlite3
import sys

folder = pathlib.Path(sys.argv[1])
for old in folder.glob("library.db*"):
    old.unlink()
# 0.1 had no filters. One that another script left on would hide all of these.
settings = folder / "settings.json"
if settings.exists():
    known = json.loads(settings.read_text())
    known.get("values", {}).pop("library_only", None)
    settings.write_text(json.dumps(known))
db = sqlite3.connect(folder / "library.db")
db.execute("PRAGMA journal_mode=WAL")
db.executescript((pathlib.Path(__file__).parent.parent / "crates/asobi-db/src/v1.sql").read_text())
for manga in range(1, 31):
    db.execute("INSERT INTO manga (id, source_id, remote_url, remote_title, user_favorite_at, state_initialized) VALUES (?, 1, ?, ?, ?, 1)",
               (manga, f"/old/{manga}", f"Old Title {manga}", 1_700_000_000_000 + manga))
    for chapter in range(20):
        db.execute("INSERT INTO chapter (manga_id, remote_url, remote_name, remote_number, remote_order, user_read) VALUES (?, ?, ?, ?, ?, ?)",
                   (manga, f"/old/{manga}/{chapter}", f"Chapter {chapter}", chapter, 20 - chapter, chapter < 10))
db.execute("INSERT INTO history (manga_id, chapter_id, read_at) SELECT manga_id, id, 1700000000000 FROM chapter WHERE id = 10")
db.execute("PRAGMA user_version = 1")
db.commit()
db.close()
