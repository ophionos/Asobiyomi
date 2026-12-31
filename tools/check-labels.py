#!/usr/bin/env python3
"""Checks the texts of the interface (docs/specs/languages.md): every label the code uses exists in English, every label is
used, every error code of the core has words, and a translation has the same places for values. Lists what a translation
lacks, without failing."""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).parent.parent
folder = root / "app/resources/i18n"
problems = []


def labels(language):
    found = {}

    def walk(value, name):
        if isinstance(value, dict):
            for key, inner in value.items():
                walk(inner, f"{name}/{key}")
        else:
            found[name] = value

    for path in sorted((folder / language).glob("*.json")):
        walk(json.loads(path.read_text()), path.stem)
    return found


english = labels("en-US")
files = {name.split("/")[0] for name in english}
code = "\n".join(p.read_text() for p in [*(root / "app/src").rglob("*.?pp"), *(root / "app/resources/xml").rglob("*.xml")])

# A text in the code that starts like a label is one. One that ends in / or _ is the start of several.
used = set()
for name in re.findall(r'"(?:@i18n/)?([a-z_]+/[A-Za-z0-9_/]+)"', code):
    if name.split("/")[0] not in files:
        continue
    matching = {l for l in english if l == name or l.startswith(name + "/") or name[-1] in "/_" and l.startswith(name)}
    if not matching:
        problems.append(f"missing in English: {name}")
    used |= matching
for name in re.findall(r'"([a-z_]+)/"', code):
    used |= {l for l in english if l.startswith(name + "/")}
# "settings/" + key: the keys are in the same file. borealis itself uses the hints.
settings = set(re.findall(r'(?:choice|toggle|choose<[\w:]+>)\("([a-z_]+)"', code))
for name in sorted(settings):
    if not any(l == f"settings/{name}" or l.startswith(f"settings/{name}/") for l in english):
        problems.append(f"missing in English: settings/{name}")
for name in sorted(english):
    key = name.split("/")
    if key[0] == "settings" and f'"{key[1]}"' not in code and name not in used or key[0] != "hints" and name not in used and name != "app/language":
        problems.append(f"never used: {name}")

rust = "\n".join(p.read_text() for d in ("asobi-core", "asobi-net") for p in (root / "crates" / d / "src").rglob("*.rs"))
listed = re.search(r"Codes:(.*?)and those in extensions", rust, re.S)[1] + re.search(r"own error codes:(.*?)\n\n", rust, re.S)[1]
codes = set(re.findall(r"`([a-z_]+)`", listed)) - {"detail"}
codes |= set(re.findall(r'(?:Fail::new|reply\.error)\("([a-z_]+)"\)', rust))
for name in sorted(codes):
    if f"errors/{name}" not in english:
        problems.append(f"an error without words: {name}")

# The forms of an amount that a language has, as in app/text/Languages.cpp. English has "one" and "other".
FORMS = {}
for languages, forms in {"ja zh ko th vi id ms": "other", "ru uk be pl": "one few many", "cs sk sr hr bs ro": "one few other",
                         "ar": "zero one two few many other", "he": "one two other"}.items():
    FORMS |= {language: set(forms.split()) for language in languages.split()}
amounts = {name[:-len("/other")] for name in english if name.endswith("/other") and name[:-len("other")] + "one" in english}

# {0} and {1} may swap what {} and {} say. A single one of something can do without its number.
places = lambda text: sorted(re.sub(r"\d", "", place) for place in re.findall(r"\{\w*\}|%\w", text))
for path in sorted(folder.iterdir()):
    if path.name == "en-US":
        continue
    other = labels(path.name)
    for name, text in other.items():
        plural = name.rsplit("/", 1)[0] + "/other"
        if name not in english and plural not in english:
            problems.append(f"{path.name}: {name} is not in English")
        elif path.name != "qps" and "%" not in text and places(text) != places(english.get(name, english.get(plural))) \
                and not (name.rsplit("/", 1)[0] in amounts and name.rsplit("/", 1)[1] in ("zero", "one", "two") and not places(text)):
            problems.append(f"{path.name}: {name} has other places for values")
    if "app/language" not in other:
        problems.append(f"{path.name}: app/language is missing, the language's own name for itself")
    needed = FORMS.get(path.name.split("-")[0], {"one", "other"})
    for name in sorted(amounts):
        there = {form for form in ("zero", "one", "two", "few", "many", "other") if f"{name}/{form}" in other}
        if there and there != needed:
            problems.append(f"{path.name}: {name} needs the forms {sorted(needed)}, and has {sorted(there)}")
    lacking = {n for n in english.keys() - other.keys() if n.rsplit("/", 1)[0] not in amounts}
    lacking |= {n for n in amounts if f"{n}/other" not in other and f"{n}/many" not in other}
    print(f"{path.name}: {len(lacking)} labels not translated" + "".join(f"\n    {n}" for n in sorted(lacking)))
print("\n".join(problems) or f"{len(english)} labels, all there and all used")
sys.exit(1 if problems else 0)
