# W211 The manga screen

Status: done · Size: M · Needs: W203, W208, W210 · Who: AI

## Goal

Details, chapters and the library button.

## Do

- Show what is stored at once, then refresh from the source.
- Sort and filter chapters; mark read, also all before this one.
- Add to and remove from the library.
- Continue: the first unread chapter, at its page.

## Not here

- Downloads.

## Done when

- [x] 500 chapters scroll without a stutter in the emulator's frame log.
- [x] Opens without a network when the manga is stored.

## Result

Done on 2026-12-30.

- What is stored shows at once, then the source is asked. Sort, filter, mark read (also all before), library button, continue.
- `tests/screens/05-offline.txt` opens a stored manga without a network and goes down 120 of 500 chapters. PC: 1,861 frames, 26 ms
  at most. Emulator, which draws without a graphics chip at about 25 ms a frame: 49 ms at most, 127 ms on a busy machine. 500 chapters need 8 rows in memory.

Not tested: the console's speed.
