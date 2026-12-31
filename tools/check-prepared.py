#!/usr/bin/env python3
"""Compares a prepared folder of the app with what a script really left there: the library and the settings, without times.
Other scripts start from the prepared one (tools/test-screens.sh), so it must not become different.
Usage: tools/check-prepared.py prepared/01-first-steps data/01-first-steps"""
import json
import pathlib
import sqlite3
import sys

# When it happened, how long it took, and what SQLite counts for itself.
IGNORED = {"read_at", "read_duration", "user_favorite_at", "state_date_fetch", "state_asked_at"}


def contents(folder):
    db = sqlite3.connect(f"file:{folder / 'library.db'}?mode=ro", uri=True)
    found = {}
    for (table,) in db.execute("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'").fetchall():
        rows = db.execute(f'SELECT * FROM "{table}"')
        names = [c[0] for c in rows.description]
        found[table] = [f"{number}: {n} = {bool(v) if n in IGNORED else v!r}" for number, row in enumerate(rows) for n, v in zip(names, row)]
    values = json.loads((folder / "settings.json").read_text())["values"]
    found["settings"] = sorted(f"{name} = {value}" for name, value in values.items())
    found["extensions"] = sorted(path.name for path in (folder / "extensions").iterdir())
    return found


prepared, left = (contents(pathlib.Path(folder)) for folder in sys.argv[1:3])
wrong = False
for table in sorted(prepared.keys() | left.keys()):
    a, b = prepared.get(table, []), left.get(table, [])
    if a != b:
        wrong = True
        print(f"WRONG {table}: the prepared library is not what the script left (crates/asobi-core/examples/make-read-library.rs)")
        for line in [f"  prepared: {x}" for x in a if x not in b][:3] + [f"  left:     {x}" for x in b if x not in a][:3]:
            print(line[:200])
sys.exit(wrong)
