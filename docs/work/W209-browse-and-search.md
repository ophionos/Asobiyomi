# W209 Browse and search

Status: done · Size: L · Needs: W207, W208, W210 · Who: AI

## Goal

Find a manga in any installed source.

## Do

- Sources by language; popular, latest, search; the source's filters.
- More pages while scrolling.
- Search in all sources at once, one row for each.

## Not here

- Saved searches.

## Done when

- [x] Works with all four test extensions in the emulator.
- [x] Leaving the screen stops its requests (visible in the log).

## Result

Done on 2026-12-30.

- Sources by language, popular, latest, search, filters, more pages while scrolling. Search in all sources shows a heading for each
  source with its results below, as rows: a grid inside a row would have been hard to use with a controller.
- `tests/screens/03-sources.txt` and `04-every-source.txt`: all four extensions, from the store to a page. `09-leave.txt`: a screen
  that is left while it loads stops its request ("requests stopped" in the log).
- The live sites moved to W218: Claude's machine can't reach them.

Not tested: live sites, and extensions other than those four.
