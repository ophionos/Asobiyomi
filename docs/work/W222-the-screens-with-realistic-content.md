# W222 The screens with realistic content

Status: done · Size: M · Needs: W221 · Who: AI

## Goal

The screens and the reader work with what real sites send: long titles, no cover, odd chapters, and pages of every shape. So far
every test manga had a short title and the same picture.

## Do

- A test site with awkward content, and a way to use real pages from a folder outside the repository.
- Look at every screen with it, and repair what looks or works wrong.

## Not here

- Real pages in the repository: never.

## Done when

- [x] A script walks through the awkward content.
- [x] The pictures were looked at, and what was wrong is repaired.
- [x] All tests, the scripts on a PC and the scripts in the emulator pass.

## Result

`tools/make-awkward-sites.py` puts long titles, missing covers, odd chapters and pages of every shape on the test site;
`11-awkward` walks through them. `ASOBI_PAGES=folder` puts real pages in their place. The app also ran on MangaDex's real catalogue
for the first time, on a PC: lists, search, details, 472 chapters and filters.

Repaired:
- "Start reading" could open a chapter in a language the user doesn't read, and the next chapter could be the same one again in
  another language or by another group (D32). Found on the real catalogue.
- A long title pushed the buttons off the manga screen. The title stands beside the cover now.
- Shortened titles with accents, Cyrillic or Japanese lost their "…", and sometimes half a letter.
- The reader's menu had no room for the chapter's name behind a long title. It has a line of its own.
- A page that the site doesn't have was blamed on the extension. The log names such pages now.
- Descriptions showed marks such as `**` and whole addresses.

Tests: 5 new ones in Rust, and `11-awkward`. Pages of Pepper&Carrot (David Revoy, CC BY 4.0), one of them in print size, were read whole,
zoomed, sideways and as a strip. Holding a key scrolls a long description to its end and back.

Not tested: covers and pages from MangaDex itself, whose picture servers Claude's machine can't reach, and any other live site.
