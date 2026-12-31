# W227 Letters that showed as boxes, and newer libraries

Status: done · Size: M · Needs: - · Who: AI, from what the owner saw on a console

## Goal

Text from a site shows as text. Libraries are up to date where that helps.

## Do

- Our own fonts behind the console's: signs, emoji, Thai, Vietnamese. Characters that show nothing must take no space and no box
- The console's second Chinese font, which borealis loads but never asks
- The log names each letter that no font has
- Compare every library with its newest version and with the known security holes

## Not here

- Arabic, Hebrew and Indian scripts: they need letters that join or run from right to left, which the drawing library can't do.
- Colored emoji.

## Done when

- [x] A title with signs, emoji, Thai and invisible characters shows without a box, on a PC and in the emulator
- [x] The Switch app builds with the new curl, and reads three sites in the emulator

## Good to know

- `tools/make-more-letters.py` makes `more.ttf` (1.5 MB) from five fonts.
- In the emulator, Japanese, Chinese and Korean stay boxes: the console has fonts for them, the emulator doesn't.
- curl goes from 8.12.1 to 8.24.0. It no longer knows `HTTP_ONLY`, so `switch/curl.sh` turns the other protocols off one by one.
- curl 8.24 also gave up at once in the emulator, over a setting about signals that the emulator refuses. `switch/curl.sh` takes that
  setting out: a Switch has no signals.
- `zip` stays at 8.6. Seven holes are known in it (RUSTSEC-2026-0367 to 0369 and 0545 to 0548), repaired in 9. None is in a part we use: they
  are about unpacking to a disk, reading as a stream, encryption, and old kinds of compression. We read APKs from memory with "deflate"
  only. Version 9 doesn't compile for the Switch, whose `libc` lacks two names it wants.

## Result

Done as described. The console's own fonts are not on this machine: which letters they lack, the log will say ("no letter for U+...").
