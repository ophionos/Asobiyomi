# W210 Images

Status: done · Size: L · Needs: W205 · Who: AI

## Goal

Covers and pages load quickly within a fixed amount of memory.

## Do

- Adapt suwayomi-nx's image loading: decode to the size needed, cut tall pages into tiles, keep a cache in memory and on
  the card.
- Pages come through the extension (it may unscramble them); covers come with the source's headers.
- Go by the file's content, not by its declared type.

## Not here

- Animated images: their first picture shows (W218). Playing them is W307.

## Done when

- [x] Damaged and huge images give an error, not a crash (reuse its fuzz tests).
- [x] The decode time of a 1000 x 1500 JPEG is shown on the diagnostics screen, for W218.

## Good to know

- suwayomi-nx measured 18 ms for that page on a first-model Switch.
- AVIF: some sources use it. Find out how many before adding a decoder.

## Result

Done on 2026-12-30.

- suwayomi-nx's image code is in `app/suwayomi`, nearly unchanged: JPEG, PNG, WebP and GIF, decoded to the size needed, cut into
  tiles, with a memory cache for pages and another for covers. Our loader (`image/ImageLoader`) is new and shorter, because
  our core fetches files and keeps them on the card.
- The page on screen goes before pages for later, one fetch serves everyone who waits for it, and a screen that closes stops its
  fetches.
- The format comes from the file's first bytes. What can't be decoded gives an error code.
- libwebp comes from its authors: devkitPro's is from before the fix of a serious hole (CVE-2023-4863).
- `tools/test-cpp.sh` runs 79 tests with a checker for wrong memory use, on GitHub too: files that are cut, damaged, huge or not
  images, and 2,400 files with random damage.
- The diagnostics screen shows the time for a 1000 x 1500 JPEG (ZL), and so does the emulator's `tests` run.

Not tested: a console's speed. No AVIF: W217 counts who needs it.
