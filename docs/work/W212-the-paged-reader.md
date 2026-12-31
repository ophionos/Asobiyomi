# W212 The paged reader

Status: done · Size: L · Needs: W210, W211 · Who: AI, the owner looks at it

## Goal

Read a chapter comfortably.

## Do

- Adapt suwayomi-nx's reader: right to left and left to right, fit, zoom, two halves of a wide page, held sideways.
- Load the next pages ahead, and the next chapter.
- Save progress in the library and in the history.

## Not here

- The long strip (W213).

## Done when

- [x] Its unit tests for page order, zoom and touch run in our build.
- [x] A turn to a loaded page never waits for the network, the card or a decoder (checked in the log).
- [x] 500 page turns in the emulator without memory growth.

## Good to know

- Write down each adapted file in CREDITS.md.

## Result

Done on 2026-12-30.

- suwayomi-nx's reader on our core: both directions, five fits, zoom, wide pages in halves, held sideways, next pages and next chapter
  loaded ahead. Progress is saved every five seconds and when leaving.
- The choice of direction and fit is for one manga or for all. borealis reads the controller itself in the reader, so the test script
  can hold buttons there.
- `tests/screens/02-reading.txt`, emulator: 502 turns, 490 of them to pages that were ready. Memory 257, 353, 345, 353, 345 MB at
  turns 100 to 500. A turn to a ready page took 80 ms at most there, 6 ms on a PC: only drawing.

Not tested: the console's speed, two fingers.
