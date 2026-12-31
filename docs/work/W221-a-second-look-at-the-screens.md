# W221 A second look at the screens

Status: done · Size: M · Needs: W220 · Who: AI

## Goal

Every screen was looked at as a new user would, and what was missing, misplaced or slow to use is better.

## Do

- "Try again" where something could not be loaded; "Loading…" in the middle.
- Know where you are: which chapter comes next, what the reading settings are now, which buttons work while reading.
- Get through long lists faster.

## Not here

- New features of stage 3, such as downloads and library updates.

## Done when

- [x] A script presses "Try again" and it asks again.
- [x] Each change is seen in a picture, light and dark.
- [x] All tests, the scripts on a PC and the scripts in the emulator pass.

## Result

Mistakes repaired:
- "Try again" was missing on every screen but the reader: the action was given away before the code looked whether there was one.
- "Loading…" and "No chapters" stood near the bottom of a manga's screen, below an empty label that took half of it.
- In a source's settings, the line between two settings ran between a setting and its own explanation.
- "Off", and buttons that can't be used yet, were hardly readable, above all in the dark look.
- When new chapters came in, the focus stayed at its place in the list instead of on its chapter.

Better:
- Under Continue stands the chapter it opens, and the page. The list of chapters opens there too, once something was read.
- ZL and ZR go through any long list a screenful at a time.
- The reading settings show what is chosen now. The reader's menu shows the button for each thing, and the first time you read, a
  message says how to open it.

Tests: `05-offline` presses "Try again", `04b` looks at a manga that still loads, `06-library` leaps three screens down and back. The
pictures were looked at in the light and the dark look.

Not tested: how it looks on a real console. The focus staying on its chapter was only read, not tried: the invented site never adds one.
