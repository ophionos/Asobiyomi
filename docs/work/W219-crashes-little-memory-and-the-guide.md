# W219 Crashes, little memory, and the guide

Status: done · Size: M · Needs: W208 · Who: AI

## Goal

The parts of W216 that need no console, so that W218 tests them too.

## Do

- A readable report after a crash, and a way out when the app crashes at every start.
- Say so when the app has little memory (started from the Album).
- A user guide.
- The notices of all included libraries, and a script that packs a release.

## Done when

- [x] After a crash the next start says so, and where the report is.
- [x] After two starts that ended early, the stored pictures are cleared and the user can reset the settings.
- [x] `docs/GUIDE.md` exists.
- [x] The app shows a notice for each library that asks for one, and a check fails when one is missing.

## Result

Done on 2026-12-30.

- `crates/asobi-core/src/last_run.rs` knows how the last run ended. `switch/crash.c` writes `crash.txt` when the processor refuses
  something, the interface when an exception of its own ends it. An exception on one screen no longer ends the app.
- `log.txt` starts anew at 1 MB; the old one stays as `log-before.txt`.
- Below 1 GB of memory the app says how to start it better.
- Threads of closed extensions gave back their 16 MB only when the app closed. Now they do when the next extension opens.
- The emulator crashed in about 3 of 8 installs of an extension: an ended thread still ran when its stack was gone (D29). After the
  change 11 of 11 rounds were clean.
- Tests: `last_run.rs`, `tests/core.rs`, and `tests/screens/07-crashed.txt` and `08-crashed-often.txt` with an invented report.
- `tools/notices.py` writes the notices, shown under **Settings > Notices of the libraries**: 179 Rust libraries, and the C and C++ ones
  from `tools/notices`. None is under the GPL or LGPL. This was not checked by a lawyer.
- `tools/release.sh` packs `asobiyomi.nro`, the guide and the credits into a zip.

Not tested: `switch/crash.c` itself. The emulator doesn't hand crashes to the app, so only a console can show it.
