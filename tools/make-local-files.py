#!/usr/bin/env python3
"""Invented manga as files on the card, for the scripts in tests/screens that say "# local files": one of two zips, a folder, an EPUB and three
files that can't be opened, and one without anything about itself: a zip, a RAR (tests/screens/packed.cbr) and an EPUB. Usage: tools/make-local-files.py folder [borders]. Needs Pillow.
With "borders" only one, a strip whose pages have empty borders (the scripts that say "# wide borders")."""
import io, pathlib, sys, zipfile
from PIL import Image, ImageDraw

out = pathlib.Path(sys.argv[1])


def page(text, color):
    im = Image.new('RGB', (800, 1200), color)
    d = ImageDraw.Draw(im)
    for y in (0, 600):
        d.rectangle([20, y + 20, 780, y + 580], outline='black', width=6, fill='white')
    d.text((60, 80), text, fill='black', font_size=60)
    data = io.BytesIO()
    im.save(data, 'PNG')
    return data.getvalue()


def chapter(to, name, pages, color, about=None):
    to.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(to, 'w') as z:
        for i in range(1, pages + 1):
            z.writestr(f'{i}.png', page(f'{name}, page {i}', color))
        if about:
            z.writestr('ComicInfo.xml', about)


def book(to, pages, color):
    """An EPUB, whose files are in another order than its pages. Without pages: a novel."""
    with zipfile.ZipFile(to, 'w') as z:
        z.writestr('mimetype', 'application/epub+zip')
        z.writestr('META-INF/container.xml', '<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>')
        items, order = '', ''
        for i in range(pages, 0, -1):
            z.writestr(f'OEBPS/images/{99 - i}.png', page(f'{to.stem}, page {i}', color))
            z.writestr(f'OEBPS/{i}.xhtml', f'<html><body><img src="images/{99 - i}.png"/></body></html>')
            items += f'<item id="i{i}" href="images/{99 - i}.png" media-type="image/png"/><item id="d{i}" href="{i}.xhtml" media-type="application/xhtml+xml"/>'
            order = f'<itemref idref="d{i}"/>{order}'
        if not pages:
            z.writestr('OEBPS/text.xhtml', '<html><body><p>Once upon a time.</p></body></html>')
            items, order = '<item id="t" href="text.xhtml" media-type="application/xhtml+xml"/>', '<itemref idref="t"/>'
        z.writestr('OEBPS/book.opf', f'<package><manifest>{items}</manifest><spine>{order}</spine></package>')


if sys.argv[2:] == ['borders']:
    # One long picture, cut into pages: a path that runs on over the edges of the pages, and balloons. The fourth page is empty, and on the
    # sixth something is wider than elsewhere.
    strip = Image.new('RGB', (800, 8 * 1100), 'white')
    d = ImageDraw.Draw(strip)
    for i in (0, 1, 2, 4, 5, 6, 7):
        y = i * 1100
        d.line([(300, y), (500, y + 550), (300, y + 1100)], fill='#9cc3e6', width=60)
        d.ellipse([160, y + 160, 420, y + 360], fill='#f3c9a5', outline='black', width=6)
        d.rectangle([380, y + 640, 640, y + 860], fill='#a8d8b9', outline='black', width=6)
        d.text((220, y + 230), f'Page {i + 1}', fill='black', font_size=44)
    d.rectangle([80, 5 * 1100 + 420, 720, 5 * 1100 + 560], fill='#d7b8e8', outline='black', width=6)
    to = out / 'Wide Borders' / 'Chapter 1'
    to.mkdir(parents=True, exist_ok=True)
    for i in range(8):
        strip.crop((0, i * 1100, 800, i * 1100 + 1100)).save(to / f'{i + 1}.png')
    sys.exit()

manga = out / 'The Paper Boat'
chapter(manga / 'Chapter 1.cbz', 'Chapter 1', 12, '#9cc3e6')
chapter(manga / 'Chapter 2.cbz', 'Chapter 2', 3, '#a8d8b9', '<ComicInfo><Title>Chapter 2: Rain</Title><Number>2</Number></ComicInfo>')
folder = manga / 'Chapter 3'
folder.mkdir()
for i in (1, 2):
    (folder / f'{i}.png').write_bytes(page(f'Chapter 3, page {i}', '#f3c9a5'))
(manga / 'Chapter 4.cbr').write_bytes(b'Rar!\x1a\x07\x01\x00')
(manga / 'Chapter 5.cbz').write_bytes(b'PK\x03\x04 cut off')
book(manga / 'Chapter 6.epub', 2, '#e6a9b8')
book(manga / 'Chapter 7.epub', 0, None)
(manga / 'ComicInfo.xml').write_text(
    '<ComicInfo><Series>The Paper Boat</Series><Writer>An Author</Writer><Genre>Adventure, Comedy</Genre>'
    '<Summary>An invented manga for tests. A boat made of paper goes further than anyone thought.</Summary></ComicInfo>')
chapter(out / '紙の船' / '第1話.zip', 'One', 2, '#d7b8e8')
(out / '紙の船' / '第2話.cbr').write_bytes((pathlib.Path(__file__).parent.parent / 'tests/screens/packed.cbr').read_bytes())
book(out / '紙の船' / '第3話.epub', 2, '#a8d8b9')
