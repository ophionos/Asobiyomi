# W309 Try it on a Switch, and release 0.2

Status: todo · Size: M · Needs: W300, W301, W302, W303, W308, W310, W311 · Who: The owner on the console, AI

## Goal

0.2 works on the owner's console, and an update from 0.1 loses nothing.

## Do

- Install 0.2 over 0.1 with a real library. Keep a copy of `library.db` first.
- Download some chapters, switch to flight mode, and read them.
- Let the console sleep during a download, wake it, and look whether it goes on.
- Fill the space limit.
- Update a large library, and read meanwhile.
- Open the big lists of W308 and note the times from the log.
- Bring GUIDE.md up to date, set the version, and run `tools/release.sh 0.2.0`.

## Done when

- [ ] Each point above says passed or failed in this file.

## Good to know

- Going back from 0.2 to 0.1 will not open the library: 0.1 leaves a newer one alone and says so. `library.db.bak` is the way back.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
