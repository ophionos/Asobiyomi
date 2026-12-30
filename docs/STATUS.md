# Status

The handoff note. Every session reads it first and updates it last. Keep it under 50 lines: overwrite, don't append.

**Stage:** 1, proof. **Now:** W101, the run on a real Switch. **Next:** W102, then W201.

## Last session (2026-12-30)

- The test app runs in the Ryubing emulator: all four extensions go from APK to page image, and 200 scrambled pages keep
  memory flat (36 MB, 62 MB at most).
- Found and worked around an emulator bug (D10).
- Wrote the architecture, the specs and stage 2's work items.

## Not proven yet

- Anything on a real console: speed, memory limits, the network, sleep, closing the app.
- Live sites. Every test so far uses invented answers.

## Known problems

- Unscrambling a page takes about 0.7 s in the emulator (W217).
- The memory guard counts the whole app, not one extension. That is wrong once there is an image cache (W204).
- dexvm doesn't check who signed an extension. Until W207, install only files you trust.

## Questions for the owner

1. Which languages should the interface have at first? Planned: English, ready for translation.
2. When should the repository go public? Planned: with 0.1, after a check of the name and the credits.
