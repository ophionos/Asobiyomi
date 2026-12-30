# W207 Install, update and remove extensions

Status: todo · Size: M · Needs: W204, W206 · Who: AI

## Goal

Extensions are installed only when their signature is right.

## Do

- APK signature check (schemes 2 and 3), against the store's key.
- The steps in the spec, and updates.
- An extension put on the card by hand needs the user's permission.
- Removing one keeps its manga in the library, marked as having no source.

## Not here

- Settings of a source (W215).

## Done when

- [ ] Tests: a changed APK, one signed by someone else, and an update with another key are all refused.

## Good to know

- This is a security check: have it reviewed on its own, by someone who didn't write it.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
