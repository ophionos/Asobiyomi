# W217 How many extensions work, and faster unscrambling

Status: todo · Size: M · Needs: W204 · Who: AI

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

- [ ] A table of failures by cause in this file.
- [ ] A scrambled page takes at most a third of today's time in the PC test.

## Good to know

- More than half of the time went into drawing pixels one by one (profile of 2026-12-30).
- Send useful fixes to dexvm-wasm, if the owner agrees.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
