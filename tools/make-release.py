#!/usr/bin/env python3
"""Puts an invented release of the app on the test site, for tests of its update (docs/TESTING.md). Nothing is published.
Usage: tools/make-release.py test-sites VERSION [asobiyomi.nro]    Without a file, the release is only a header and a few letters, and so
is an app in test-sites that the running one takes for its own file."""
import hashlib
import json
import pathlib
import random
import struct
import sys
import zipfile

NOTES = """## New in this version

- This release is **invented**, for a test.
- Reading works as before.

### Repaired

- A long line about something that was repaired, so that the test shows what happens when the words don't fit on one line of the screen any more.
"""


def program(words):
    """As short as the app accepts, with something behind it that can't be packed, so that there is a progress to see."""
    size = 0x1000
    head = bytearray(size)
    head[0x10:0x14] = b"NRO0"
    head[0x18:0x1C] = struct.pack("<I", size)
    head[0x80 : 0x80 + len(words)] = words.encode()
    return bytes(head) + random.Random(1).randbytes(3 << 20)


sites, version = pathlib.Path(sys.argv[1]), sys.argv[2]
app = pathlib.Path(sys.argv[3]).read_bytes() if len(sys.argv) > 3 else program(version)
if len(sys.argv) <= 3:
    (sites / "asobiyomi.nro").write_bytes(program("this one"))
    (sites / "own-file").write_text("asobiyomi.nro")
folder = sites / "release"
folder.mkdir(exist_ok=True)
name = f"asobiyomi-{version}.zip"
with zipfile.ZipFile(folder / name, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("switch/asobiyomi.nro", app)
packed = (folder / name).read_bytes()
(folder / "checksums.txt").write_text(f"{hashlib.sha256(packed).hexdigest()}  {name}\n")
files = f"https://github.com/ophionos/Asobiyomi/releases/download/v{version}/"
assets = [{"name": n, "size": (folder / n).stat().st_size, "browser_download_url": files + n} for n in (name, "checksums.txt")]
(folder / "latest.json").write_text(json.dumps({"tag_name": f"v{version}", "body": NOTES, "assets": assets}))
answers = sites / "answers.json"
others = json.loads(answers.read_text()) if answers.exists() else []
own = [["/Asobiyomi/releases/latest", "release/latest.json"]] + [[files + n, f"release/{n}"] for n in (name, "checksums.txt")]
answers.write_text(json.dumps(own + others))
