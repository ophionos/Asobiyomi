#!/usr/bin/env python3
"""Checks that every link between the documents leads somewhere, that nothing names an old work item (D39),
and that new decisions have files of their own (docs/decisions)."""
import pathlib
import re
import subprocess
import sys

root = pathlib.Path(__file__).parent.parent
problems = []
for path in [*root.glob("*.md"), *root.glob("docs/**/*.md"), *root.glob(".github/**/*.md")]:
    for link in re.findall(r"\]\(([^)#]+)[^)]*\)", path.read_text()):
        if "://" not in link and not (path.parent / link).exists():
            problems.append(f"{path.relative_to(root)}: the link to {link} leads nowhere")

# Work was in files called W101 to W405 before it went to GitHub's issues.
files = subprocess.check_output(["git", "ls-files", "-z"], cwd=root, text=True).split("\0")
for name in filter(None, files):
    path = root / name
    if name.startswith("vendor/") or name in ("docs/DECISIONS.md", "tools/check-docs.py") or not path.is_file():
        continue
    try:
        text = path.read_text()
    except UnicodeDecodeError:
        continue
    for item in re.findall(r"\bW[1-4]\d\d\b", text):
        problems.append(f"{name}: names {item}, which is an issue on GitHub now")
for number in re.findall(r"^\*\*D(\d+)\.", (root / "docs/DECISIONS.md").read_text(), re.M):
    if int(number) > 51:
        problems.append(f"docs/DECISIONS.md: D{number} is new, so it goes into a file in docs/decisions")
for path in (root / "docs/decisions").iterdir():
    if not re.fullmatch(r"\d{4}-\d\d-\d\d-[a-z0-9-]+\.md", path.name):
        problems.append(f"docs/decisions/{path.name}: the name should be like 2026-12-31-subject.md")
print("\n".join(problems) or "the documents are consistent")
sys.exit(1 if problems else 0)
