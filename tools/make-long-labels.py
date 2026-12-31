#!/usr/bin/env python3
"""Makes a made-up language, qps, out of the English texts: a third longer, with accents, between brackets. What is cut off on a screen would be
cut off in many languages, and what has no brackets doesn't come from the files. Never in a release: tools/test-screens.sh puts it beside the
built desktop app. Usage: tools/make-long-labels.py folder    (writes folder/qps)"""
import json
import pathlib
import re
import sys

SOURCE = pathlib.Path(__file__).parent.parent / "app/resources/i18n/en-US"
ACCENTS = str.maketrans("aeiouAEIOUcnsz", "àéïöûÅÉÎÕÜçñšž")


def longer(text):
    # app/src/script.cpp turns them back, so that the scripts find the words they wait for.
    # Patterns for dates, and texts without a word: as they are.
    if "%" in text or not re.search("[A-Za-z]{2}", text):
        return text
    parts = re.split(r"(\{\w*\})", text)
    words = "".join(part if part.startswith("{") else part.translate(ACCENTS) for part in parts)
    more = max(2, len(text) // 3)
    return "⟦" + words + " ¦" + ("lorem ipsum dolor sit amet " * (more // 20 + 1))[:more].strip() + "⟧"


def walk(value):
    return {key: walk(inner) for key, inner in value.items()} if isinstance(value, dict) else longer(value)


out = pathlib.Path(sys.argv[1]) / "qps"
out.mkdir(parents=True, exist_ok=True)
for path in SOURCE.glob("*.json"):
    (out / path.name).write_text(json.dumps(walk(json.loads(path.read_text())), ensure_ascii=False, indent=2) + "\n")
