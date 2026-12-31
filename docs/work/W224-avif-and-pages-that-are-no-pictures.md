# W224 AVIF, and pages that are no pictures

Status: done · Size: M · Needs: W210 · Who: AI

## Goal

A page in the AVIF format shows. When a site sends something else than a picture, the app says so.

## Do

- A decoder for AVIF, for pages and covers
- A message of its own for a web page in place of a picture, which isn't kept on the card
- The first bytes of anything unknown in the log
- Plain words when an extension asks to log in "via WebView" (found by the owner too)

## Not here

- JPEG XL: nothing we saw uses it. The log would show it now.
- Passing a site's browser check, or logging in with a browser: PLAN.md leaves both out

## Done when

- [x] Tests decode AVIF with 8 and 10 bits and with transparency, and survive damaged files
- [x] `11-awkward` shows an AVIF page and the new message, on a PC and in the emulator

## Good to know

- Found by the owner on the console (W218): a chapter of Solo Leveling on Comico.moe said "a format that the app doesn't know". The log
  didn't say which. AVIF was the known gap, and a web page would have given the same message.

## Result

libavif 1.4.2 from its authors on devkitPro's dav1d 1.5.0 (D34). The diagnostics measure an AVIF page too.

Not tested: the site itself, so what it sent is still unknown, and a console's speed with AVIF.
