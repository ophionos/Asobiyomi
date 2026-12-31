# W207 Install, update and remove extensions

Status: done · Size: M · Needs: W204, W206 · Who: AI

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

- [x] Tests: a changed APK, one signed by someone else, and an update with another key are all refused.

## Good to know

- This is a security check: have it reviewed on its own, by someone who didn't write it.

## Result

Done on 2026-12-30 in the core: `signature.rs` checks who signed a file, `extensions.rs` installs, updates and removes.

- Nothing is opened before its signature is right. The check is stricter than Android's: every signature in the file must be right.
- It is checked again each time an extension opens. A file changed on the card afterwards doesn't run.
- The tests make their own keys. They change every byte of a signed file, cut it off, and claim someone else's certificate. A second
  set goes through the app's own requests: another extension's file, another version, another key in the store, an update with another
  key.
- All four test extensions pass the check.

**Still to do before 0.1:** someone who didn't write it should review `signature.rs` (about 250 lines). That is in W216 now.
