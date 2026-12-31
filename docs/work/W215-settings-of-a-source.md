# W215 Settings of a source

Status: done · Size: M · Needs: W207, W208 · Who: AI

## Goal

Change what an extension lets the user change (language, quality, login).

## Do

- Switches, lists, multiple choice, text. dexvm already reports them.
- Stored for each source, and given back when the extension opens.

## Not here

- Logins that need a web page.

## Done when

- [x] MangaDex's settings can be changed, and are still there after a restart.

## Good to know

- About 550 of 1,839 extensions had settings when we counted.

## Result

Done on 2026-12-30.

- Switches, lists, multiple choice and text, stored for each extension and given back when it opens.
- `tests/screens/03-sources.txt` changes MangaDex's cover quality, `04-every-source.txt` finds it changed after a restart.

Not tested: a login.
