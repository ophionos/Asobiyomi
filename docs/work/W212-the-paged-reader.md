# W212 The paged reader

Status: todo · Size: L · Needs: W210, W211 · Who: AI, the owner looks at it

## Goal

Read a chapter comfortably.

## Do

- Adapt suwayomi-nx's reader: right to left and left to right, fit, zoom, two halves of a wide page, held sideways.
- Load the next pages ahead, and the next chapter.
- Save progress in the library and in the history.

## Not here

- The long strip (W213).

## Done when

- [ ] Its unit tests for page order, zoom and touch run in our build.
- [ ] A turn to a loaded page never waits for the network, the card or a decoder (checked in the log).
- [ ] 500 page turns in the emulator without memory growth.

## Good to know

- Write down each adapted file in CREDITS.md.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
