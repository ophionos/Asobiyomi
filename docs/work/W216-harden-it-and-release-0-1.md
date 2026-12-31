# W216 Harden it, and release 0.1

Status: todo · Size: L · Needs: W218 · Who: AI and the owner

## Goal

A version that others can use.

## Do

- Fix what W218 finds: defects only. Refinements go to 0.2, W300 (D36).
- Set the version in `crates/asobi-core/Cargo.toml` to 0.1.0, build, then `tools/release.sh 0.1.0`. It makes the zip for the SD card,
  and keeps the `.elf` that turns crash addresses into function names.
- A check of the name. (Crash handling, the Album, the guide, the licences and the packing are done: W219.)
- A first review of the Rust and C++ by an experienced developer.
- A separate review of `crates/asobi-core/src/signature.rs` by someone who didn't write it (from W207).

## Done when

- [ ] Every row of PLAN.md's stage 2 works on the owner's console. No fixed week of use (D36).

## Good to know

- Ask a Japanese speaker about the name before going public.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
