# W206 Extension stores

Status: done · Size: M · Needs: W203, W205 · Who: AI

## Goal

The user adds a store and sees its extensions.

## Do

- All formats in docs/specs/extension-stores.md.
- Refresh, remove, and the list with language and adult filters.

## Not here

- Installing (W207).

## Done when

- [x] Tests with invented stores in every format, and with damaged ones.

## Good to know

- Tests must not use a real store's address (CLAUDE.md).

## Result

Done on 2026-12-30 in the core: `crates/asobi-core/src/stores.rs` and `extensions.rs`. Every format in the spec is read, checked
against Mihon's own code. The tests cut invented stores off at every byte and change every byte: always an error, never a crash.

- A store without a proper signing key is refused, because nothing from it could be installed.
- The lists are kept in `stores.json`, so that the screen has something to show without a network.
- Extensions made for an older Mihon are listed as `too_old`, not hidden: otherwise people would search for them.

The screen comes with W209. Not tested: a real store, on purpose (CLAUDE.md).
