#!/usr/bin/env python3
"""Makes the invented pages in app/resources/benchmark, which the benchmarks in the app unpack and decode (docs/TESTING.md). They are kept
in the repository, so this only needs to run again to change them. Needs python3-pil, rar, p7zip-full, libjxl-tools, webp and ffmpeg.
Usage: tools/make-benchmark-files.py"""
import pathlib
import random
import subprocess
import tempfile
from PIL import Image, ImageDraw, ImageFilter

PAGES = 6
PICTURES = 6
out = pathlib.Path(__file__).resolve().parent.parent / "app/resources/benchmark"
out.mkdir(parents=True, exist_ok=True)


def page(number, size, color):
    """Panels with lines, screentone and soft shades: about as hard to pack and to decode as a drawn page."""
    dice = random.Random(number)
    width, height = size
    image = Image.new("RGB", size, "white")
    draw = ImageDraw.Draw(image)
    for row in range(3):
        for column in range(2):
            left, top = 30 + column * (width // 2), 30 + row * (height // 3)
            right, bottom = left + width // 2 - 50, top + height // 3 - 50
            tone = tuple(dice.randint(90, 250) for _ in range(3)) if color else (dice.randint(150, 250),) * 3
            draw.rectangle((left, top, right, bottom), fill=tone, outline="black", width=5)
            for y in range(top + 8, bottom - 8, 7):
                for x in range(left + 8 + y % 2 * 3, right - 8, 7):
                    if (x - left) * dice.random() > (right - left) * 0.35:
                        draw.ellipse((x, y, x + 3, y + 3), fill="black")
            for _ in range(40):
                x, y = dice.randint(left + 10, right - 60), dice.randint(top + 10, bottom - 60)
                draw.line((x, y, x + dice.randint(-9, 50), y + dice.randint(0, 50)), fill="black", width=dice.randint(1, 5))
    return image.filter(ImageFilter.GaussianBlur(0.6))


def run(*command):
    subprocess.run([str(c) for c in command], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


with tempfile.TemporaryDirectory() as folder:
    folder = pathlib.Path(folder)
    names = []
    for n in range(PAGES):
        names.append(f"page {n + 1}.jpg")
        page(n, (1000, 1500), n % 4 == 0).save(folder / names[-1], quality=60)
    for name in ("pages.rar", "pages.7z"):
        (out / name).unlink(missing_ok=True)
    files = [folder / n for n in names]
    run("rar", "a", "-ep", "-s", "-m3", out / "pages.rar", *files)
    run("7z", "a", out / "pages.7z", *files)

    # A page that moves: a few pictures, each a little different.
    still = page(99, (720, 1080), True)
    for n in range(PICTURES):
        moved = still.copy()
        moved.paste(still.crop((60, 400, 360, 700)), (60 + n * 50, 400 + n * 20))
        moved.save(folder / f"moving-{n}.png")
    pictures = folder / "moving-%d.png"
    run("ffmpeg", "-y", "-framerate", 10, "-i", pictures, "-c:v", "libwebp_anim", "-quality", 50, "-loop", 0, out / "moving.webp")
    run("ffmpeg", "-y", "-framerate", 10, "-i", pictures, "-c:v", "libsvtav1", "-crf", 40, "-pix_fmt", "yuv420p", out / "moving.avif")
    run("ffmpeg", "-y", "-framerate", 10, "-i", pictures, "-f", "apng", folder / "moving.apng")
    run("cjxl", folder / "moving.apng", out / "moving.jxl", "-d", 3)
