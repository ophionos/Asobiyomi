# Status

The handoff note. Every session reads it first and updates it last. Keep it under 50 lines: overwrite, don't append.

**Stage:** 2, first usable version. **Now:** W210, images. **Next:** W208, then stores and installing (W206, W207).

**No console until 0.1** (D15). Don't ask the owner to test on one before W218. The owner asked for work towards 0.1 without stopping
for questions: take the recommended decision and write it down.

## Last session (2026-12-30)

- W201: the real app starts, in the emulator and on a Linux desktop.
- W202, W203: the library is there, in SQLite. 200 kills in the emulator and 3,000 simulated power cuts didn't damage it.
- W204: each open extension has its own thread, so a slow site holds up nobody.
- W205: our own network client, with HTTPS that also works in the emulator.
- None of this shows on the screen yet: the app still has one screen, and the hidden diagnostics (−).

## Not proven yet

- Anything on a real console: speed, memory limits, the network, sleep, closing the app, drawing with deko3d, the system's own font,
  a real power cut, and whether threads on the other two cores help.
- Live sites. Claude's machine can't reach them. `EMULATOR_RUN=live` tries them (W209).
- The full list is in PLAN.md, "Needs a console".

## Known problems

- Without a console's firmware the pictures of the buttons are missing or wrong (W208).
- Unscrambling a page takes about 0.6 s in the emulator (W217).
- dexvm doesn't check who signed an extension. Until W207, install only files you trust.

## Questions for the owner

1. When should the repository go public? Planned: with 0.1, after a check of the name and the credits.
