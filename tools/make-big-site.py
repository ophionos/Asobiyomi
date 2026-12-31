#!/usr/bin/env python3
"""A list of 18,000 invented manga in one answer for MangaDex, and 5,000 chapters in each of them, for the scripts in tests/screens
that say "# big". Usage: tools/make-big-site.py test-sites-folder [manga] [chapters]"""
import json, os, sys, uuid

out = sys.argv[1]
manga, chapters = (int(n) for n in (sys.argv[2:] + ['18000', '5000'][len(sys.argv) - 2:]))
os.makedirs(out + '/big', exist_ok=True)
DAY = '2024-01-01T00:00:00+00:00'


def ident(i):
    return str(uuid.UUID(int=(8 << 100) + i, version=4))


def collection(data, offset=0, total=0):
    return {'result': 'ok', 'response': 'collection', 'data': data, 'limit': 500, 'offset': offset, 'total': total or len(data)}


def one(i):
    return {'id': ident(i), 'type': 'manga', 'attributes': {
        'title': {'en': f'Invented Manga With a Name of Usual Length, {i}'}, 'altTitles': [], 'description': {'en': 'Text.'},
        'isLocked': False, 'links': {}, 'originalLanguage': 'ja', 'lastVolume': '', 'lastChapter': '', 'publicationDemographic': None,
        'status': 'ongoing', 'year': 2020, 'contentRating': 'safe', 'tags': [], 'state': 'published',
        'chapterNumbersResetOnNewVolume': False, 'createdAt': DAY, 'updatedAt': DAY, 'version': 3,
        'availableTranslatedLanguages': ['en'], 'latestUploadedChapter': ident(1)}, 'relationships': []}


def chapter(n):
    return {'id': ident(1000000 + n), 'type': 'chapter', 'attributes': {
        'volume': None, 'chapter': str(n), 'title': f'What Happened on Day {n}', 'translatedLanguage': 'en', 'externalUrl': None,
        'isUnavailable': False, 'publishAt': DAY, 'readableAt': DAY, 'createdAt': DAY, 'updatedAt': DAY, 'pages': 8, 'version': 3},
        'relationships': [{'id': ident(500000), 'type': 'scanlation_group', 'attributes': {'name': 'An Invented Group'}}]}


def write(name, data):
    json.dump(data, open(f'{out}/big/{name}', 'w'))


write('list.json', collection([one(i) for i in range(manga)]))
feeds = range(0, chapters, 500)
for at in feeds:
    write(f'feed-{at}.json', collection([chapter(n) for n in range(chapters - at, max(chapters - at - 500, 0), -1)], at, chapters))
write('statistics.json', {'result': 'ok', 'statistics': {}})
write('aggregate.json', {'result': 'ok', 'volumes': {}})
write('manga.json', {'result': 'ok', 'response': 'entity', 'data': one(0)})
json.dump([[f'offset={at}&', f'big/feed-{at}.json'] for at in feeds if at] + [[part, 'big/' + name] for part, name in (('/statistics/', 'statistics.json'), ('/aggregate', 'aggregate.json'),
          ('/feed', 'feed-0.json'), ('api.mangadex.org/manga?', 'list.json'), ('api.mangadex.org/manga/', 'manga.json'))],
          open(out + '/answers.json', 'w'))
