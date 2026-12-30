# W202 SQLite on the Switch

Status: done · Size: M · Needs: W201 · Who: AI

## Goal

Know that a database on the SD card survives a crash.

## Do

- Build SQLite for the Switch (the `rusqlite` crate's bundled copy is the first thing to try).
- Find settings that work without file locks and memory-mapped files.
- A test that writes in a loop and is killed at random, 200 times in the emulator, then checks the database.

## Not here

- The library's tables (W203).

## Done when

- [x] No damaged database after 200 kills in the emulator.
- [x] A build that times 1,000 small writes and survives a pulled plug is ready for W218.

## Good to know

- exFAT cards lose data more easily than FAT32. Test both if possible.
- If this fails, the fallback is one JSON file per manga, written as a whole. Decide here, not later.

## Result

Done on 2026-12-30. `rusqlite`'s own copy of SQLite builds for the Switch. It reaches the card through our own small file code
(`crates/asobi-db/src/vfs.rs`), which needs neither locks nor mapped files. The settings and their reasons are in D21.

- **Killed 200 times in the emulator** at a random moment of writing, with a check at each next start and one by a PC at the end:
  no damage, and nothing lost that was reported as saved. `EMULATOR_RUN=kills` repeats it.
- **3,000 simulated power cuts on a PC** (`tests/power.rs`). A kill can't show a power cut: the system still writes what the app
  gave it. So the test plays a card that loses or half-writes anything that wasn't confirmed. No damage.
- The diagnostics have two new buttons for W218: L times 1,000 small changes, R writes until the plug is pulled, and checks
  what is left the next time it is pressed. In the emulator a change takes under 1 ms.

Not tested: a real card, exFAT, and a card that lies about having saved. The fallback (one file for each manga) isn't needed so far.
