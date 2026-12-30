# W201 The app's skeleton: C++ screens on a Rust core

Status: doing · Size: L · Needs: W101 · Who: AI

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

- [ ] The desktop build shows the screen in a test on GitHub.
- [ ] The emulator log shows `ping` answered.
- [ ] Quitting with + frees everything: 20 starts in a row work.

## Good to know

- wotlk-nx links Rust into a C++ program with a libnx start-up. Our test app does it the other way round. Try C++ main
  first: borealis expects it.
- borealis draws with deko3d or OpenGL. Check both in the emulator, and keep the one that works in both places.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
