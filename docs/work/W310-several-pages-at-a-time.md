# W310 Several pages at a time

Status: doing · Size: L · Needs: - · Who: AI, the owner tries it on the console

## Goal

A chapter loads as fast as in Mihon: several pages at once, and the page on screen first.

## Do

- Measure first: a chapter from a test site that takes 500 ms for each picture.
- Split a page into three steps: the extension says what it would ask for, our own threads fetch it, and the extension finishes the
  picture (unscrambles, decrypts). Only the first and the last need the extension's thread.
- A page where that doesn't work goes the old way: an extension that sends more than one request for it, or that changes its mind.
- The order as in Mihon: the page on screen, the ones beside it, then ahead. 3 at once, then up to 5. Leaving a page behind cancels it.
- Keep to an extension's own limit of requests per second. It must count each request once.
- Load further ahead than 3 pages onto the card. Decoding stays as it is, because that is what needs memory.
- Keep the lists of pages on the card, so that a chapter opens again without asking.
- Try HTTP/2 and note the difference. Keep it only if it is worth the larger app.

## Not here

- Downloads: W301 uses this.

## Done when

- [ ] A PC test with a slow test site loads 20 pages in less than a third of today's time.
- [ ] The scrambled pages of the Shonen Jump+ extension are the same as before, byte for byte.
- [ ] A test with a limit of requests per second shows that it is kept.
- [ ] All screen scripts pass, on a PC and in the emulator.

## Good to know

- Today: `Extension::image` in `asobi-engine` fetches and finishes a page in one go, on the extension's thread.
- `op_image_request` in `vendor/dexvm-bridge/src/engine.rs` already runs an extension up to its first request and records that, without
  sending it. The last step, giving it the answer afterwards, is new. Not tried yet: this is the risk of the item.
- Mihon's way: `HttpPageLoader.kt` (`loadByRollingChunked`).
- Images that wait for the extension take memory twice for a moment. Count them (ARCHITECTURE.md, Memory).

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
