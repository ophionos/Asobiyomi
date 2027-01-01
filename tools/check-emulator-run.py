#!/usr/bin/env python3
"""Checks a run of the app in the emulator. Usage: check-emulator-run.py tests|starts|kills|gives-up|network|live|screens card-folder picture-folder count"""
import pathlib
import re
import sqlite3
import subprocess
import sys

from PIL import Image, ImageChops, ImageStat

mode, card, pictures, starts = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3]), int(sys.argv[4])
log = (card / "log.txt").read_text() if (card / "log.txt").exists() else ""
root = pathlib.Path(__file__).parent.parent
version = re.search(r'^version = "(.+)"', (root / "crates/asobi-core/Cargo.toml").read_text(), re.M)[1]
problems = []


def check(ok, text):
    print(("ok    " if ok else "WRONG ") + text)
    if not ok:
        problems.append(text)


if mode == "kills":
    # What was reported as saved before each kill, and what the next start found.
    saved, found, saves, wrong = 0, 0, 0, []
    for line in log.splitlines():
        if m := re.fullmatch(r"changed (\d+)", line):
            saved = int(m[1])
            saves += 1
        elif m := re.fullmatch(r"found (\d+), undamaged", line):
            found += 1
            # One more is right too: killed between saving and saying so.
            if int(m[1]) not in (saved, saved + 1):
                wrong.append(f"{saved} saved, {m[1]} found")
            saved = int(m[1])
    check(found == starts + 1, f"checks of the database after a kill: {found - 1} of {starts}")
    check(not wrong, f"every change that was saved is still there, {saves} in all {wrong[:5]}")
    check("PANIC" not in log and "FAILED" not in log, "no failure in the log")
    database = sqlite3.connect(card / "out/writes.db")
    check(database.execute("PRAGMA integrity_check").fetchone()[0] == "ok", "a PC reads the database too")
    sys.exit(1 if problems else 0)

if mode == "gives-up":
    for how, who in [("abort", "abort"), ("fill", "libnx or deko3d")]:
        report = card / f"crash-{how}.txt"
        text = report.read_text() if report.exists() else ""
        print(text)
        check(f"Asobiyomi {version} gave up: {who}" in text, f"{how}: there is a report, and it says who gave up")
        check(text.count("\nfrom 0x") >= 3, f"{how}: it names the places in the program")
        check(re.search(r"^memory: \d+ of \d+ MB$", text, re.M), f"{how}: it says how much memory was in use")
    sys.exit(1 if problems else 0)

runs = starts if mode in ("starts", "screens") else 1
for line, what in [
    ("ping answered", "the core answered"),
    (f"interface ready, core version {version}", "the first screen got the answer"),
    ("interface closed", "the interface closed"),
    ("core stopped", "the core stopped"),
]:
    count = len(re.findall(f"^{re.escape(line)}", log, re.M))
    # The diagnostics and the settings ask the core again.
    if line.startswith("core stopped") and count < runs:
        # Ryubing itself sometimes crashes while the app closes its window, also when nothing is going on (docs/TESTING.md).
        ended = len(list(pictures.glob("ended-*.log")))
        print(f"      the emulator crashed {ended} times while the app was closing")
        count += min(ended, log.count("interface closed") - count)
    check(count == runs or line == "ping answered" and count > runs, f"{what}: {count} of {runs} times")
if mode not in ("network", "live"):
    check("PANIC" not in log and "FAILED" not in log, "no failure in the log")

if mode == "screens":
    check(log.count("script finished") == runs, "every script reached its end")
    print(f"      {len(re.findall('^picture ', log, re.M))} pictures to look at")
    sys.exit(1 if problems else 0)

picture = pictures / ("screen-start-1.png" if mode == "starts" else f"screen-{mode}.png")
text = ""
if picture.exists():
    # Twice as large reads better.
    image = Image.open(picture).convert("L")
    image.resize((image.width * 2, image.height * 2)).save(pictures / "ocr.png")
    text = subprocess.run(["tesseract", pictures / "ocr.png", "-", "--psm", "11"], capture_output=True, text=True).stdout
wanted = {"tests": ["Benchmarks", "20 pages"], "network": ["Benchmarks"], "live": ["Benchmarks"]}.get(mode, ["Welcome"])
check(all(w in text for w in wanted), f"the picture shows {' and '.join(map(repr, wanted))}")

if mode == "live":
    check("4 of 4 passed" in log, "all four extensions went from APK to image on their real sites")

if mode == "network":
    check("PANIC" not in log, "no crash")
    check("3 of 4 passed" in log, "three sites worked over HTTPS")
    failure = re.search(r"^FAILED .*", log[log.find("mangapill"):], re.M)
    check(failure and "certificate" in failure[0], f"the one with a wrong certificate was refused: {failure and failure[0]}")

if mode == "tests":
    check("4 of 4 passed" in log, "all four extensions went from APK to image")
    check("200 pages" in log, "200 scrambled pages in a row")
    check(len(re.findall(r"ms each, .* ms at most", log)) == 2, "300 small changes to a database, timed twice")
    check(len(re.findall(r"^drawing .* at most", log, re.M)) == 5, "the benchmarks came as far as the last drawing")
    report = next(card.glob("benchmark-*.txt"), None)
    check(report is not None and "firmware" in report.read_text(), "their report was kept, and names the console")
    if report:
        print(report.read_text())
    check("autorun finished" in log, "the tests reached their end")
    sites = root / "crates/asobi-testsites/sites"
    result = next((card / "out").glob("*shonenjumpplus*"), None)
    check(result is not None, "the unscrambled picture was saved")
    if result:
        def difference(a, b):
            images = [Image.open(p).convert("RGB") for p in (a, b)]
            return sum(ImageStat.Stat(ImageChops.difference(*images)).mean) / 3
        after = difference(result, sites / "plain.jpg")
        before = difference(sites / "scrambled.jpg", sites / "plain.jpg")
        check(after < before / 4, f"it matches the original (difference {after:.1f}, scrambled {before:.1f})")
sys.exit(1 if problems else 0)
