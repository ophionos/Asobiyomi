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

Not tested: the console's speed. In the emulator, frames of 100 to 350 ms come again and again while scrolling through 1,000 covers (not
once, as this file first said); on a PC none is above 20 ms. Two causes were found:

- borealis built the button bar anew at every step, on every open screen. Ours (`app/src/ui/button_bar.cpp`) changes only what is
  different: 0.001 ms instead of 0.58 ms for a step on a PC.
- borealis waits for the graphics chip each time a picture is handed over. Now it is one cover in a frame at most, not a whole row. The
  emulator draws without a graphics chip, so each wait takes 50 to 75 ms there. A console should need a few: W218 looks at it.
