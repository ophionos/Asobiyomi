"""Awkward but realistic answers for MangaDex, for the scripts in tests/screens that say "# awkward".
Usage: tools/make-awkward-sites.py test-sites-folder [folder with real pages]. Needs Pillow.
Real pages are used in the order of their names, and never belong in the repository."""
import glob, json, os, shutil, sys, uuid
from PIL import Image, ImageDraw

out = sys.argv[1]
real = sorted(glob.glob(sys.argv[2] + '/*')) if len(sys.argv) > 2 else []
os.makedirs(out + '/awkward', exist_ok=True)
answers = []


def answer(part, name, data=None):
    if data is not None:
        json.dump(data, open(f'{out}/awkward/{name}', 'w'))
    answers.append([part, 'awkward/' + name])


def ident(i):
    return str(uuid.UUID(int=(7 << 100) + i, version=4))


def picture(name, size, color, text, mode='RGB'):
    im = Image.new('RGB', size, color)
    d = ImageDraw.Draw(im)
    w, h = size
    # Panels, so that it is plain where a page begins and ends.
    for y in range(0, h, max(200, h // 4)):
        d.rectangle([14, y + 14, w - 14, y + max(200, h // 4) - 8], outline='black', width=5, fill='white')
        d.text((40, y + 40), f'{text} / {y}', fill='black', font_size=min(w, 900) // 14)
    im.convert(mode).save(f'{out}/awkward/{name}', quality=85)


LONG = 'I Was Reborn as the Weakest Vending Machine in Another World, but My Coffee Is So Good That the Demon King Wants to Marry Me'
WORDS = ('A quiet clerk wakes up in a world of swords. **Nobody** there has ever tasted coffee.\n\n'
         '---\n\n- [Official site](https://x.example/a/very/long/address/that/does/not/break/anywhere/at/all)\n- Winner of a prize\n\n') * 6
# title, description, authors, tags, chapters, cover
MANGA = [
    (LONG, WORDS, ['Someone With A Rather Long Name', 'Another Person', 'A Third One'], 14, 'odd', (600, 900)),
    ('Supercalifragilisticexpialidocious' * 2, '', [], 0, 'none', None),
    ('Éclair & Žluťoučký kůň: “Déjà vu” – №1 <b>½</b>', 'Short.', ['Ö'], 1, 'one', (1200, 500)),
    ('A', 'One line that is just a little longer than the column on the left is wide.', ['B'], 3, 'strip', (300, 1200)),
    ('Signs ♥★♪ → 😀✨ ไทย 𝐁𝐨𝐥𝐝\u200b\ufe0f end', 'Việt Nam: ấm áp, ữ. ☆ ♡ 【ok】 \u200bnothing\u2060 to\ufeff see', ['ŁŞ'], 1, 'one', None),
    ('Лучшая книга о море и ветре, которую никто не читал', WORDS, ['Иван'], 5, 'odd', (60, 90)),
    ('The cover is gone', 'It answers 404.', ['C'], 2, 'odd', 'gone'),
] + [('Some chapters are missing', 'It starts with the second.', ['D'], 4, 'gaps', (512, 728))
] + [(f'Ordinary Manga, Volume {i}', 'Text.', ['D'], 4, 'odd', (512, 728)) for i in range(9, 17)] + [
    ('مغامرات القط الأسود (الجزء 2)', 'قصة قصيرة عن قطة سوداء تسافر حول العالم مع صديقها Tom بحثًا عن أفضل فنجان قهوة. ' * 3
     + '\n\nNaruto هو اسم معروف، ولكن هذه قصة أخرى!', ['سارة'], 1, 'one', None),
    ('القط', 'Tom', ['سارة'], 1, 'one', None),
    ('הרפתקאות החתול השחור: ספר 3', 'סיפור קצר על חתול שחור שיוצא למסע סביב העולם עם Tom, ומחפש את הקפה הטוב ביותר (באמת). ' * 3, ['דנה'], 1, 'one', None),
    ('काली बिल्ली की यात्रा और क्षत्रिय', 'हिन्दी: एक काली बिल्ली दुनिया की सैर करती है। বাংলা: কালো বিড়ালের ভ্রমণ। ਪੰਜਾਬੀ: ਕਾਲੀ ਬਿੱਲੀ। ગુજરાતી: કાળી બિલાડી. '
     'ଓଡ଼ିଆ: କଳା ବିଲେଇ। தமிழ்: கருப்புப் பூனையின் பயணம். తెలుగు: నల్ల పిల్లి ప్రయాణం. ಕನ್ನಡ: ಕಪ್ಪು ಬೆಕ್ಕಿನ ಪ್ರಯಾಣ. '
     'മലയാളം: കറുത്ത പൂച്ചയുടെ യാത്ര. සිංහල: කළු පූසාගේ ගමන.', ['मीरा'], 1, 'one', None)]
COLORS = ['#d9b38c', '#8cb3d9', '#b3d98c', '#d98cb3', '#b38cd9', '#8cd9b3']


def chapter(manga, n, number, volume, title, groups, pages, outside=None):
    related = [{'id': ident(5000 + k), 'type': 'scanlation_group', 'attributes': {'name': g}} for k, g in enumerate(groups)]
    return {'id': ident(100000 + manga * 1000 + n), 'type': 'chapter', 'attributes': {
        'volume': volume, 'chapter': number, 'title': title, 'translatedLanguage': 'en', 'externalUrl': outside, 'isUnavailable': False,
        'publishAt': '2024-01-01T00:00:00+00:00', 'readableAt': '2024-01-01T00:00:00+00:00', 'createdAt': '2024-01-01T00:00:00+00:00',
        'updatedAt': '2024-01-01T00:00:00+00:00', 'pages': pages, 'version': 3},
        'relationships': related + [{'id': ident(manga), 'type': 'manga'}]}


def chapters(manga, kind):
    if kind == 'none':
        return []
    if kind == 'one':
        return [chapter(manga, 0, None, None, 'Oneshot', ['Solo'], 1)]
    if kind == 'strip':
        return [chapter(manga, n, str(n), None, None, ['Long Strip Fans'], 8) for n in range(3, 0, -1)]
    if kind == 'gaps':
        numbers = ['15', '12', None, '11.5', '10', '3', '2']
        return [chapter(manga, 9 - n, number, None, None if number else 'Extra', ['Solo'], 2) for n, number in enumerate(numbers)]
    return [
        chapter(manga, 9, '12', '2', 'The Extraordinarily Long Title of a Chapter That Explains Everything That Happens in It, and Then Some More',
                ['First Group With a Long Name', 'Second Group', 'The Third Group of Them'], 8),
        chapter(manga, 8, '11.5', '2', 'Extra', ['Solo'], 8),
        chapter(manga, 7, '11', '2', '', ['Solo'], 8),
        chapter(manga, 6, '11', '2', 'The same chapter by others', ['Others'], 8),
        chapter(manga, 5, '10', None, None, [], 8),
        chapter(manga, 4, '9', '1', 'Page 3 is broken, page 4 is gone', ['Broken'], 8),
    ]


def collection(data):
    return {'result': 'ok', 'response': 'collection', 'data': data, 'limit': 500, 'offset': 0, 'total': len(data)}


SHAPES = {
    'odd': [(1100, 1600), (2200, 1600), (800, 1130), (1100, 1600), (1100, 1600), (1600, 2400), (3000, 900), (1100, 1600)],
    'one': [(900, 1400)],
    'strip': [(800, 6000)] * 8,
    'gaps': [(900, 1400)] * 2,
}
for kind, sizes in SHAPES.items():
    for i, size in enumerate(sizes):
        picture(f'{kind}-{i}.jpg', size, COLORS[i % 6], f'{kind} page {i + 1}', 'L' if i == 2 else 'RGB')
# An animation as large as a page: a square that moves down.
moving = []
for i in range(8):
    moving.append(Image.new('RGB', (800, 1200), COLORS[4]))
    ImageDraw.Draw(moving[i]).rectangle([200, 100 + 100 * i, 600, 300 + 100 * i], outline='black', width=8, fill='white')
moving[0].save(f'{out}/awkward/page-moving.webp', save_all=True, append_images=moving[1:], duration=120, loop=0, quality=80)
# Page 4 has empty borders.
bordered = Image.new('RGB', SHAPES['odd'][3], 'white')
bordered.paste(Image.open(f'{out}/awkward/odd-3.jpg').resize((700, 1100)), (150, 300))
bordered.save(f'{out}/awkward/odd-3.jpg', quality=85)
for i, page in enumerate(real[:len(SHAPES['odd'])]):
    Image.open(page).convert('RGB').save(f'{out}/awkward/odd-{i}.jpg', quality=92)

all_manga = []
answer('/statistics/', 'statistics.json', {'result': 'ok', 'statistics': {}})
for i, (title, text, people, tags, kind, cover) in enumerate(MANGA):
    m = {'id': ident(i), 'type': 'manga', 'attributes': {
        'title': {'en': title}, 'altTitles': [], 'description': {'en': text}, 'isLocked': False, 'links': {}, 'originalLanguage': 'ja',
        'lastVolume': '', 'lastChapter': '', 'publicationDemographic': None, 'status': 'ongoing', 'year': 2020, 'contentRating': 'safe',
        'tags': [{'id': ident(9000 + t), 'type': 'tag', 'attributes': {'name': {'en': f'Rather Long Tag {t}'}, 'description': {}, 'group': 'genre',
                  'version': 1}, 'relationships': []} for t in range(tags)],
        'state': 'published', 'chapterNumbersResetOnNewVolume': False, 'createdAt': '2020-01-01T00:00:00+00:00',
        'updatedAt': '2025-01-01T00:00:00+00:00', 'version': 3, 'availableTranslatedLanguages': ['en'], 'latestUploadedChapter': ident(1)},
        'relationships': [{'id': ident(3000 + k), 'type': 'author', 'attributes': {'name': p}} for k, p in enumerate(people)]
        + ([{'id': ident(4000 + i), 'type': 'cover_art', 'attributes': {'fileName': f'cover-{i}.jpg', 'volume': '1', 'locale': 'ja'}}] if cover else [])}
    all_manga.append(m)
    if cover:
        if cover != 'gone':
            picture(f'cover-{i}.jpg', cover, COLORS[i % 6], str(i))
        answer(f'/covers/{ident(i)}/', f'cover-{i}.jpg')
    mine = chapters(i, kind)
    answer(f'/manga/{ident(i)}/aggregate', 'aggregate.json', {'result': 'ok', 'volumes': {}})
    answer(f'/manga/{ident(i)}/feed', f'feed-{i}.json', collection(mine))
    for c in mine:
        n = c['id']
        files = [f'{kind}-{p}.jpg' for p in range(len(SHAPES[kind]))]
        if kind == 'strip':
            files[1] = 'page-moving.webp'
        if 'broken' in (c['attributes']['title'] or ''):
            files[2:6] = ['broken.jpg', 'gone.jpg', 'lost.jpg', 'page.html', 'page.avif', 'page.jxl', 'huge.png', 'long.jpg', 'moving.webp']
        answer(f'/at-home/server/{n}', f'home-{n}.json', {'result': 'ok', 'baseUrl': 'https://node.mangadex.example', 'chapter': {
            'hash': 'awkward', 'data': files, 'dataSaver': files}})
    answer(f'/manga/{ident(i)}', f'manga-{i}.json', {'result': 'ok', 'response': 'entity', 'data': m})
open(out + '/awkward/broken.jpg', 'wb').write(open(out + '/awkward/odd-0.jpg', 'rb').read()[:300] + b'not a picture')
open(out + '/awkward/page.html', 'w').write('<!DOCTYPE html><html><body>Checking your browser</body></html>')
# Each was too large once: over 128 MB while it is decoded, and over 16,384 pixels long.
for name, size in ('huge.png', (5400, 7600)), ('long.jpg', (1000, 21000)):
    picture = Image.new('RGB', size, COLORS[1])
    ImageDraw.Draw(picture).ellipse((size[0] // 4, size[1] // 4, size[0] * 3 // 4, size[1] * 3 // 4), fill=COLORS[0])
    picture.save(f'{out}/awkward/{name}')
for name in 'page.avif', 'page.jxl', 'animated.webp':
    shutil.copy(os.path.dirname(__file__) + '/../app/suwayomi/tests/images/' + name, f'{out}/awkward/{name.replace("animated", "moving")}')
for name in sorted({f'{k}-{p}.jpg' for k in SHAPES for p in range(len(SHAPES[k]))} | {'broken.jpg', 'gone.jpg', 'page.html', 'page.avif', 'page.jxl', 'huge.png', 'long.jpg', 'moving.webp', 'page-moving.webp'}):
    answer('/awkward/' + name, name)
answers.append(['/awkward/lost.jpg', 'error:connection: The site hung up in the middle of the picture, and said so at some length'])
answer('api.mangadex.org/manga?', 'list.json', collection(all_manga))
json.dump(answers, open(out + '/answers.json', 'w'))
