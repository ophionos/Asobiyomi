# W210 Images

Status: todo · Size: L · Needs: W205 · Who: AI

## Goal

Covers and pages load quickly within a fixed amount of memory.

## Do

- Adapt suwayomi-nx's image loading: decode to the size needed, cut tall pages into tiles, keep a cache in memory and on
  the card.
- Pages come through the extension (it may unscramble them); covers come with the source's headers.
- Go by the file's content, not by its declared type.

## Not here

- Animated images.

## Done when

- [ ] Damaged and huge images give an error, not a crash (reuse its fuzz tests).
- [ ] The decode time of a 1000 x 1500 JPEG is shown on the diagnostics screen, for W218.

## Good to know

- suwayomi-nx measured 18 ms for that page on a first-model Switch.
- AVIF: some sources use it. Find out how many before adding a decoder.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
