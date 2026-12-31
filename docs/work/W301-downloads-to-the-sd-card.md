# W301 Downloads to the SD card

Status: todo · Size: L · Needs: W310 · Who: AI, the owner tries it on the console

## Goal

Chapters can be downloaded, stay until the user removes them, and never fill the card.

## Do

- Download one chapter, all unread ones, or the next few, from the manga screen. A mark on each downloaded chapter.
- A screen with the queue: progress, pause, cancel, try again. The queue survives a restart.
- One file for each chapter (`.cbz`), in folders named after the source and the manga. A chapter counts only when its file is
  complete (rule 6 in ARCHITECTURE.md).
- A limit for the space, on its own and not shared with the covers and pages of W226. When it is reached, downloading stops and says so.
- Remove one, those already read, or all of a manga.
- Two settings that are off at first, as in Mihon: download the next chapters while reading, and remove a chapter after reading.
- The page being read goes before downloads: an extension does one thing at a time.
- The database gets its second version: a table for downloads, tested from the first version.
- A chapter that the source no longer lists stays if it is downloaded (docs/specs/library.md).

## Not here

- Opening downloaded chapters without a network: W302.
- Reading `.cbz` files from elsewhere: W306.
- Downloading while the app is closed or the console sleeps. The Switch doesn't allow it.

## Done when

- [ ] A PC test downloads a chapter, is cut off in the middle, starts again and ends with a whole file.
- [ ] A test fills the limit: nothing is deleted, and the user is told.
- [ ] A library of version 0.1 opens in 0.2 with everything in it.
- [ ] A screen script walks through download, queue and removal, on a PC and in the emulator.

## Good to know

- Mihon saves `.cbz` by default, and adds a short code to a chapter's file name so that two with the same name don't collide.
- The card is often FAT32 or exFAT: names may not have `\ / : * ? " < > |`, and case doesn't count.
- Pages are packed images already: put them into the file without compressing them again. `zip` is in the project.
- The console goes to sleep by itself. `appletSetAutoSleepDisabled` in libnx should prevent it while a download runs. Not tried.
- Many small files are slow on the card, which is one more reason for one file for each chapter.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
