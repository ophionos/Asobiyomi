#!/usr/bin/env python3
"""Checks a run of the app in the emulator. Usage: check-emulator-run.py tests|starts card-folder picture-folder starts"""
import pathlib
import re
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


runs = starts if mode == "starts" else 1
for line, what in [
    ("ping answered", "the core answered"),
    (f"home shows core version {version}", "the first screen got the answer"),
    ("interface closed", "the interface closed"),
    ("core stopped", "the core stopped"),
]:
    count = len(re.findall(f"^{re.escape(line)}", log, re.M))
    check(count == runs, f"{what}: {count} of {runs} times")
check("PANIC" not in log and "FAILED" not in log, "no failure in the log")

picture = pictures / ("screen-start-1.png" if mode == "starts" else "screen-tests.png")
text = ""
if picture.exists():
    # Twice as large reads better.
    image = Image.open(picture).convert("L")
    image.resize((image.width * 2, image.height * 2)).save(pictures / "ocr.png")
    text = subprocess.run(["tesseract", pictures / "ocr.png", "-", "--psm", "11"], capture_output=True, text=True).stdout
wanted = ["Diagnostics", "20 pages"] if mode == "tests" else [f"Core version {version}"]
check(all(w in text for w in wanted), f"the picture shows {' and '.join(map(repr, wanted))}")

if mode == "tests":
    check("4 of 4 passed" in log, "all four extensions went from APK to image")
    check("200 pages" in log, "200 scrambled pages in a row")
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
