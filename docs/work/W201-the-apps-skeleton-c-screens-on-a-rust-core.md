# W201 The app's skeleton: C++ screens on a Rust core

Status: done · Size: L · Needs: W101 · Who: AI

## Goal

The real app starts, shows one borealis screen, and gets its text from Rust.

## Do

- `app/`: CMake, borealis at a fixed commit, builds for the Switch and for a Linux desktop.
- `crates/asobi-core`: requests in, events out, as in ARCHITECTURE.md. One request: `ping`.
- The GitHub build makes `asobiyomi.nro`, and the emulator job starts it.
- Fold the test app into it as a hidden diagnostics screen, then delete `switch/app`.

## Not here

- Real screens (W208).

## Done when

- [x] The desktop build shows the screen in a test on GitHub.
- [x] The emulator log shows `ping` answered.
- [x] Quitting with + frees everything: 20 starts in a row work.

## Good to know

- wotlk-nx links Rust into a C++ program with a libnx start-up. Our test app does it the other way round. Try C++ main
  first: borealis expects it.
- borealis draws with deko3d or OpenGL. Check both in the emulator, and keep the one that works in both places.

## Result

Done on 2026-12-30. `app/` (C++, borealis) shows one screen with a sentence from a label file and the version number that the
Rust core answers to `ping`. C++ has the `main`, and it worked at the first try (D17). The test app is now the hidden
diagnostics screen (−), and `switch/app` is gone.

**Tested:** the desktop app's screens are read from pictures, it closes with + and starts 20 times. In the emulator, 20 starts
in a row, each closed with +: each time `ping` was answered, every thread ended and the log was closed. Memory in use at the end was
about 0.1 MB above the start, the same each time. All four extensions and 200 scrambled pages pass, at 60 MB. That is flat, but
more than the 36 MB of the test app.

**deko3d or OpenGL:** both work in the emulator. deko3d stays the default (D17).

**Found on the way:** two GPL files in borealis (D20), Nintendo's fonts in its demo (D19), and two things that Ryubing without
firmware can't do: the system's fonts (`switch/startup.c`) and C++ exceptions (D18).

**Not tested:** anything on a console, including which of deko3d and OpenGL is better there, the system's own font, and
the pictures of the buttons. "Real sites" in the diagnostics was not tried. "Back" on the first screen should do nothing, going by borealis's code.
