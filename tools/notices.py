#!/usr/bin/env python3
"""Writes app/resources/notices.txt: the notices that the licences of the included libraries want to see in every copy.

  tools/notices.py          after the Rust libraries changed (downloads them if needed)
  tools/notices.py --check  does the file name exactly the libraries in switch/core/Cargo.lock? Needs no download

The C and C++ libraries' texts are in tools/notices, one file each. A library under "MIT or Apache-2.0" is used under Apache-2.0, whose text
is in the app already. Sections are separated by a form feed; the first line of each is its title."""
import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "app/resources/notices.txt"
OURS = ("asobi-", "dexvm")
# In the lock file, but switched off.
UNUSED = {"zune-png"}
# Licences that ask for nothing in a copy without source.
SILENT = {"Unlicense", "0BSD", "Zlib"}
# For a library that names its licence but brings no text.
TEMPLATES = {"BSD-3-Clause": "template-bsd-3.txt", "MIT": "template-mit.txt"}


def locked():
    text = (ROOT / "switch/core/Cargo.lock").read_text()
    found = re.findall(r'name = "([^"]+)"\nversion = "([^"]+)"', text)
    return {f"{n} {v}" for n, v in found if not n.startswith(OURS) and n not in UNUSED}


def named():
    return set(re.findall(r"^\* (\S+ \S+)$", OUT.read_text(), re.M))


def choices(licence):
    """What can't be avoided, and whether Apache-2.0 can be chosen."""
    parts = [p.strip(" ()") for p in licence.replace("/", " OR ").split(" AND ")]
    must = []
    for part in parts:
        options = [o.strip() for o in part.split(" OR ")]
        if "Apache-2.0" in options or SILENT & set(options):
            continue
        must.append(options[0])
    return must


def texts(folder, must):
    files = [f for f in sorted(folder.iterdir()) if re.match(r"(LICEN|COPYING|NOTICE|COPYRIGHT)", f.name, re.I) and f.is_file()]
    if must != ["MIT"]:
        files = [f for f in files if not re.search(r"APACHE|MIT", f.name, re.I)] or files
    return [f.read_text(errors="replace").replace("\f", "\n").strip() for f in files]


def write():
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=ROOT / "switch/core",
                                     capture_output=True, check=True).stdout)
    packages = sorted((p for p in meta["packages"] if not p["name"].startswith(OURS)), key=lambda p: p["name"])
    sections, plain, mpl = {}, [], []
    for p in packages:
        name, folder = f"{p['name']} {p['version']}", pathlib.Path(p["manifest_path"]).parent
        must = choices(p["license"])
        notice = [f for f in folder.iterdir() if f.name.upper().startswith("NOTICE")]
        if not must and not notice:
            plain.append(name)
            continue
        if must == ["MPL-2.0"]:
            mpl.append(p)
            continue
        found = texts(folder, must)
        if not found and len(must) == 1 and must[0] in TEMPLATES:
            authors = ", ".join(re.sub(r" <.*", "", a) for a in p["authors"]) or f"the authors of {p['name']}"
            found = [(ROOT / "tools/notices" / TEMPLATES[must[0]]).read_text().replace("AUTHORS", authors, 1).strip()]
        if not found:
            sys.exit(f"{name} ({p['license']}) has no text: add one by hand")
        # Several libraries from one author share a text.
        sections.setdefault("\n\n".join(found), []).append(name)
    out = []
    for f in sorted((ROOT / "tools/notices").glob("*.txt")):
        if not f.name.startswith("template-"):
            out.append(f"{f.stem}\n\n{f.read_text().strip()}")
    for text, names in sections.items():
        out.append(", ".join(n.split()[0] for n in names) + "\n\n" + "\n".join(f"* {n}" for n in names) + f"\n\n{text}")
    text = next(t for p in mpl for t in texts(pathlib.Path(p["manifest_path"]).parent, ["MPL-2.0"]))
    out.append("Mozilla Public License 2.0\n\n" + "\n".join(f"* {p['name']} {p['version']}" for p in mpl)
               + "\n\nThese are included unchanged. Their source:\n"
               + "\n".join(f"https://crates.io/crates/{p['name']}/{p['version']}" for p in mpl) + f"\n\n{text}")
    out.sort(key=str.lower)
    out.insert(0, "Apache License 2.0\n\nThese libraries are used under this licence, or under one that asks for no notice. Its text is under "
               "\"Credits and licences\". Rust's standard library belongs here too.\n\n" + "\n".join(f"* {n}" for n in plain))
    OUT.write_text("\f".join(out) + "\n")
    print(f"{OUT.relative_to(ROOT)}: {len(out)} sections, {len(packages)} Rust libraries, {OUT.stat().st_size // 1024} KB")


if "--check" not in sys.argv:
    write()
missing, extra = locked() - named(), named() - locked()
if missing or extra:
    sys.exit(f"app/resources/notices.txt is old: run tools/notices.py. Missing: {sorted(missing)}. Too many: {sorted(extra)}")
print("the notices name every Rust library")
