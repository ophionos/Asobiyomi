# W208 Tabs, settings and the look

Status: done · Size: M · Needs: W201 · Who: AI, the owner judges it

## Goal

The frame that every screen uses.

## Do

- Tabs, bottom bar, menus, messages, the four states of a screen.
- Light and dark, following the console.
- All text from JSON files, as docs/specs/languages.md says, English first. A check in the PC tests finds missing and
  unused labels.
- Settings file with a version number.

## Not here

- Content of the screens.

## Done when

- [x] Every item can be reached with a controller, and by touch.

## Good to know

- Without a console's firmware there are no pictures for the buttons, on a PC and in the emulator. The bottom bar shows wrong
  icons there (D19). An open icon font would fix it.
- borealis's own pop-up messages are under the GPL and left out (D20). Write ours, without looking at theirs, and put them in
  place of `app/replacements/borealis/core/notification_manager.hpp`.
- borealis has no plus or minus key on a PC: `app/src/main.cpp` adds them.

## Result

Done on 2026-12-30.

- Five tabs, a bar that shows the buttons, menus, questions, short messages, and the four states of each screen. Everything is built in
  C++ (`app/src/ui`, `app/src/screens`), lists reuse their rows.
- Light and dark follow the console. All text is in `app/resources/i18n/en-US`; `tools/check-labels.py` finds missing and unused
  labels. Settings are in `settings.json` with a version number.
- Our own short messages replace borealis's, and a small font of ours draws the buttons where the console's font is missing.
- A test script presses buttons and touches the screen by itself (docs/TESTING.md). It walked through the screens on a PC and in the
  emulator, with a controller, and with only touch on a PC.
- Whether the owner likes the look moved to W218: it needs the owner, and nothing waits for it.

Not tested: a real touch screen, the TV, the console's own font.
