# W310 Several pages at a time

Status: done · Size: L · Needs: - · Who: AI, the owner tries it on the console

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

- [x] A PC test with a slow test site loads 20 pages in less than a third of today's time.
- [x] The scrambled pages of the Shonen Jump+ extension are the same as before, byte for byte.
- [x] A test with a limit of requests per second shows that it is kept.
- [x] All screen scripts pass, on a PC and in the emulator.

## Good to know

- Today: `Extension::image` in `asobi-engine` fetches and finishes a page in one go, on the extension's thread.
- `op_image_request` in `vendor/dexvm-bridge/src/engine.rs` already runs an extension up to its first request and records that, without
  sending it. The last step, giving it the answer afterwards, is new. Not tried yet: this is the risk of the item.
- Mihon's way: `HttpPageLoader.kt` (`loadByRollingChunked`).
- Images that wait for the extension take memory twice for a moment. Count them (ARCHITECTURE.md, Memory).

## Result

Built on 2026-12-31. A page now takes three steps, decided in `crates/asobi-core/src/page_loads.rs` (D38):

| 20 pages, half a second for each picture, on a PC | Before | Now |
|---|---|---|
| Mangapill | 10.1 s | 2.5 s |
| Shonen Jump+, scrambled | 10.5 s | 2.9 s |

- 3 pages at once until three have come, then 5. From the Album 2. First what the reader shows or is about to show, in the order it asks, then
  15 pages ahead (from the Album 5), which are only stored on the card. One place stays free for a page someone turns to.
- Mihon loads the whole chapter ahead. 15 seemed enough, and spares the sites when someone only looks in.
- An extension's limit of requests per second counts each request once. While one waits for it, finished pages of the same extension go on.
- The list of pages is on the card. If a page fails with a list that is older than five minutes, the list is asked for again, once.
- An extension that asks for another address the second time gets its picture all the same. From then on its pages load one by one. None
  of the four extensions in the tests does so.
- HTTP/2: tried with curl alone, 20 pages of a free comic, 5 at once. HTTP/1.1 took 4.7 to 6.8 seconds. HTTP/2 took 1.3, 21
  and 75 seconds, the last two with three failures each. Too unsteady to promise anything. Left out.

Tested on a PC: pictures of all four extensions in three steps are the same as in one, byte for byte; an extension made for the test
(`crates/asobi-engine/tests/awkward`) with limits, a lock, changing addresses and two requests for one picture; cancelling; an old list;
all C++ tests and screen scripts.

Not tested: a real console, live sites, and extensions beyond those. A source that sends each picture through a redirect still fetches the second
half of the way on the extension's thread, one at a time.

Found on the way: dexvm doesn't know `java.util.concurrent.TimeUnit`, which older extensions may use for their limit of requests. The survey (W217)
would show how many do.
