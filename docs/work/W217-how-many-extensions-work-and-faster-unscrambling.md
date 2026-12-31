# W217 How many extensions work, and faster unscrambling

Status: done · Size: M · Needs: W204 · Who: AI

## Goal

Know what dexvm can't do, and fix the slowest part.

## Do

- A tool that opens every extension of a store given by the user, asks for its sources, and lists what fails and why.
- Copy whole rows when an image block isn't scaled or see-through: today each pixel is handled on its own.
- Count the extensions that mention AVIF or JPEG XL, to decide about a decoder (W210 has none).
- Hand over pixels instead of packing them as PNG.

## Not here

- Fixing every extension.

## Done when

- [x] A table of failures by cause in this file.
- [x] A scrambled page takes at most a third of today's time in the PC test.

## Good to know

- More than half of the time went into drawing pixels one by one (profile of 2026-12-30).
- Send useful fixes to dexvm-wasm, if the owner agrees.

## Result

Done on 2026-12-30.

**The survey.** `cargo run --release -p asobi-core --example survey -- address-or-folder` opens every extension of a store or folder, each
in its own process, asks for sources, filters, settings, popular and search on an empty page, and makes this table. It also counts who
names AVIF or JPEG XL. No site is asked for anything, only the store.

| Extensions | Step | Cause | For example |
|---|---|---|---|
| 0 of 4 | - | the four test extensions do everything | - |

None of the four needs AVIF or JPEG XL. **The table for a whole store is still open:** it needs a store's address, which only the owner has. It is a step of W218.

**Unscrambling.** Every part of a picture copied both whole pictures first and then looked at every pixel of the page. Now a part is
copied row by row. 49 ms became 14 ms for the test page (`--example unscramble-time`). 300 random drawings are the same as before,
pixel for pixel (a test in `graphics.rs`).

**Pixels instead of PNG: no.** Packing takes 3.5 of the 14 ms, but unpacked pages would need about four times the space on the card
(D28).
