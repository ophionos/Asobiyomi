#!/usr/bin/env python3
"""Checks an offline run of the test app from its SD card folder: the log, and the picture that had to be unscrambled."""
import pathlib
import sys

from PIL import Image, ImageChops, ImageStat

card = pathlib.Path(sys.argv[1])
log = (card / "log.txt").read_text() if (card / "log.txt").exists() else ""
problems = []


def check(ok, text):
    print(("ok    " if ok else "WRONG ") + text)
    if not ok:
        problems.append(text)


check("4 of 4 passed" in log, "all four extensions went from APK to image")
check("200 pages" in log, "200 scrambled pages in a row")
check("PANIC" not in log and "FAILED" not in log, "no failure in the log")
check("autorun finished" in log, "the app reached its end")

sites = pathlib.Path(__file__).parent.parent / "crates/asobi-testsites/sites"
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
