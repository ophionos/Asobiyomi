#!/usr/bin/env python3
"""Checks that the documents agree: every work item has a file and a row with the same status, title and needs, every item
it needs exists and is done before it starts, and every link leads somewhere."""
import pathlib
import re
import sys

root = pathlib.Path(__file__).parent.parent
problems, items = [], {}
for path in sorted((root / "docs/work").glob("W*.md")):
    text = path.read_text()
    head = re.match(r"# (W\d+) (.+)\n\nStatus: (\w+) · Size: (\w) · Needs: (.+?) · Who: ", text)
    if not head:
        problems.append(f"{path.name}: the first lines don't follow _TEMPLATE.md")
        continue
    items[head[1]] = dict(title=head[2], status=head[3], size=head[4], needs=head[5], open="- [ ]" in text)

rows = {m[1]: m for m in re.finditer(r"\| \[(W\d+)\]\(.+?\) \| (.+?) \| (.+?) \| (\w) \| (\w+) \|",
                                     (root / "docs/ROADMAP.md").read_text())}
for name in sorted(items.keys() ^ rows.keys()):
    problems.append(f"{name}: only in {'docs/work' if name in items else 'ROADMAP.md'}")
for name, item in items.items():
    if name in rows and rows[name].groups()[1:] != (item["title"], item["needs"], item["size"], item["status"]):
        problems.append(f"{name}: ROADMAP.md and its file differ in title, needs, size or status")
    if item["status"] not in ("todo", "doing", "done", "blocked"):
        problems.append(f"{name}: unknown status {item['status']}")
    if item["status"] == "done" and item["open"]:
        problems.append(f"{name}: done, but a box is not ticked")
    for need in re.findall(r"W\d+", item["needs"]):
        if need not in items:
            problems.append(f"{name}: needs {need}, which doesn't exist")
        elif item["status"] in ("doing", "done") and items[need]["status"] != "done":
            problems.append(f"{name}: is {item['status']}, but {need} isn't done")

for path in [*root.glob("*.md"), *root.glob("docs/**/*.md")]:
    for link in re.findall(r"\]\(([^)#]+)[^)]*\)", path.read_text()):
        if "://" not in link and not (path.parent / link).exists():
            problems.append(f"{path.relative_to(root)}: the link to {link} leads nowhere")
print("\n".join(problems) or f"{len(items)} work items, all consistent")
sys.exit(1 if problems else 0)
