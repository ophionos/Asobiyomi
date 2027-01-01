#!/usr/bin/env python3
"""Which scripts of tests/screens one machine runs (tools/test-screens.sh, .github/workflows/pc.yml), longest first.
Usage: tools/share-scripts.py 1/2    the first of two halves. Scripts that go on after each other stay together.
       tools/share-scripts.py few    those with the line "# also for drafts\""""
import pathlib
import re
import sys

folder = pathlib.Path(__file__).parent.parent / "tests/screens"
texts = {path.stem: path.read_text() for path in sorted(folder.glob("*.txt"))}
texts = {name: text for name, text in texts.items() if "\n# only in the emulator" not in text}
if sys.argv[1] == "few":
    shared = [name for name, text in texts.items() if "\n# also for drafts\n" in text]
else:
    part, parts = map(int, sys.argv[1].split("/"))
    # What these leave is there from the start, so nobody needs them.
    prepared = ("01-first-steps", "02-reading")

    def first(name):
        after = re.search(r"^# after ([^ :\n]+)", texts[name], re.M)
        return name if not after or after[1] in prepared else first(after[1])

    groups = {}
    for name in texts:
        groups.setdefault(first(name), []).append(name)
    # The number of steps says well enough how long one takes. The longest first, each to who has the least.
    weight = {name: len(text.splitlines()) + sum(map(int, re.findall(r"^sleep (\d+)", text, re.M))) / 500 for name, text in texts.items()}
    halves = [[] for _ in range(parts)]
    for group in sorted(groups.values(), key=lambda g: (-sum(weight[n] for n in g), g)):
        min(halves, key=lambda h: sum(weight[n] for n in h)).extend(group)
    shared = halves[part - 1]
print("\n".join(f"tests/screens/{name}.txt" for name in shared))
