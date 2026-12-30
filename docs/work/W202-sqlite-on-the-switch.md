# W202 SQLite on the Switch

Status: todo · Size: M · Needs: W201 · Who: AI

## Goal

Know that a database on the SD card survives a crash.

## Do

- Build SQLite for the Switch (the `rusqlite` crate's bundled copy is the first thing to try).
- Find settings that work without file locks and memory-mapped files.
- A test that writes in a loop and is killed at random, 200 times in the emulator, then checks the database.

## Not here

- The library's tables (W203).

## Done when

- [ ] No damaged database after 200 kills in the emulator.
- [ ] A build that times 1,000 small writes and survives a pulled plug is ready for W218.

## Good to know

- exFAT cards lose data more easily than FAT32. Test both if possible.
- If this fails, the fallback is one JSON file per manga, written as a whole. Decide here, not later.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
