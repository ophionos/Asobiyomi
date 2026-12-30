# W208 Tabs, settings and the look

Status: doing · Size: M · Needs: W201 · Who: AI, the owner judges it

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

- [ ] Every item can be reached with a controller, and by touch.
- [ ] The owner has seen pictures from the emulator and agreed.

## Good to know

- Without a console's firmware there are no pictures for the buttons, on a PC and in the emulator. The bottom bar shows wrong
  icons there (D19). An open icon font would fix it.
- borealis's own pop-up messages are under the GPL and left out (D20). Write ours, without looking at theirs, and put them in
  place of `app/replacements/borealis/core/notification_manager.hpp`.
- borealis has no plus or minus key on a PC: `app/src/main.cpp` adds them.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
