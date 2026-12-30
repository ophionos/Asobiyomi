# Status

The handoff note. Every session reads it first and updates it last. Keep it under 50 lines: overwrite, don't append.

**Stage:** 2, first usable version. **Now:** nothing started. **Next:** W202, SQLite on the Switch.

**No console until 0.1** (D15). Don't ask the owner to test on one before W218.

## Last session (2026-12-30)

- W201: the real app starts, in the emulator and on a Linux desktop. C++ draws one screen with borealis, and the Rust core answers
  its `ping`. The old test app is a hidden screen in it (−).
- Claude's cloud machine can build the Switch app and run the emulator itself. TESTING.md says how, and what a new machine
  needs first. No need to wait for GitHub.
- borealis had two GPL files and two of Nintendo's fonts. Neither is in our app (D19, D20).

## Not proven yet

- Anything on a real console: speed, memory limits, the network, sleep, closing the app. New with W201: drawing with deko3d, and
  the system's own font.
- Live sites. Every test so far uses invented answers (W205 changes that).
- The full list is in PLAN.md, "Needs a console".

## Known problems

- Without a console's firmware the pictures of the buttons are missing or wrong (W208).
- Unscrambling a page takes about 0.6 s in the emulator (W217).
- The memory guard counts the whole app, not one extension. That is wrong once there is an image cache (W204).
- dexvm doesn't check who signed an extension. Until W207, install only files you trust.

## Questions for the owner

1. When should the repository go public? Planned: with 0.1, after a check of the name and the credits.
