# W213 The long strip

Status: done · Size: M · Needs: W212 · Who: AI, the owner looks at it

## Goal

Webtoons scroll as one strip.

## Do

- Adapt its strip: tiles, momentum, zoom, the next chapter below.
- Choose it by itself for tall pages and for manga tagged as webtoons; remember the choice for each manga.

## Done when

- [x] Scrolling a 30-page chapter uploads at most one tile a frame (checked in the log).

## Result

Done on 2026-12-30.

- suwayomi-nx's strip on our core: tiles, momentum, zoom, the next chapter below. Tall pages and webtoon genres choose it; the choice
  is kept for each manga.
- `tests/screens/02-reading.txt`: 1,471 frames in the emulator and 4,409 on a PC, never more than one tile in a frame.
- After a pause it goes on at the top of the page, not at the exact spot.

Not tested: the console's speed.
