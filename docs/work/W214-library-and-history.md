# W214 Library and history

Status: done · Size: M · Needs: W211, W212 · Who: AI

## Goal

The two screens the app opens with.

## Do

- Library grid with unread counts, sorting and search.
- History by day, continue, remove.
- What to do on the first start (docs/specs/screens.md).

## Not here

- Categories, updates.

## Done when

- [x] 1,000 manga scroll with a fixed number of views and covers in memory.
- [x] Both work without a network.

## Result

Done on 2026-12-30.

- Library with unread counts, five orders and search; history by day, continue, remove. The first start explains what to do and leads
  to the stores.
- `tests/screens/06-library.txt`: 1,001 manga in 18 to 24 views with 4 MB of covers. `05-offline.txt`: both without a network.

Not tested: the console's speed. In the emulator one frame took 329 to 985 ms the
first time and 173 ms the second, on a PC 37 ms at most. Probably the emulator translating code: W218 looks at it.
