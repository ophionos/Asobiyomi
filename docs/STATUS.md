# Status

The handoff note. Every session reads it first and updates it last. Keep it under 50 lines: overwrite, don't append.

**Stage:** 2, first usable version. **0.1:** built, only defects go in (D36); W218, the run on a real Switch, and W216, the release, are open.
**0.2:** has begun on its own branch, on top of 0.1. W310 is built. **Next:** W308.

## Last session (2026-12-30 and 31)

- W310: a chapter's pages load several at a time (D38), 15 ahead onto the card, and a chapter opens again without asking the site.
- W208 to W220: every screen, crash reports, the user guide, faster unscrambling, the release's packing, and a review of all the code.
- W221: a second look at the screens: "Try again" nearly everywhere, and ZL and ZR leap through lists. W222: realistic content and MangaDex's real catalogue. A chapter comes once, in a language the user chose (D32).
- W223: MangaDex accepts only TLS 1.3, and the Switch app ended at 1.2. The first finding on a console, repaired in 0.0.6 (D33).
- W224 to W226, from what the owner found and asked for: AVIF, a web page in place of a picture, tabs in the title bar, a limit for the
  space on the card.
- W227: signs, emoji and Thai showed as boxes on the console. Newer curl. Larger pictures show, and animated WebP pages.
- Coomer's whole list at once used up all memory: extensions are now cleaned up during a request (D37), without
  mixing up results since 0.0.9. Running out leaves a report.
- Scripts walk through every screen, on a PC and in the emulator (docs/TESTING.md, "Walking through the screens").

## Not proven yet

- W310 on a console: whether pages really come faster, five fetches at once over its Wi-Fi, and memory from the Album.
- Most things on a real console (it starts, and installs an extension over HTTPS): speed, memory limits, sites, sleep, closing the app, drawing with deko3d, the system's own font,
  a real power cut, a real touch screen, the crash report, and whether threads on the other two cores help.
- Live sites, except MangaDex's lists on a PC and in the emulator (not its pictures), and any extension except the four in the tests.
- The full list is in PLAN.md, "Needs a console".

## Known problems

- Scrolling through covers stutters in the emulator: borealis waits for the graphics chip at each new picture, and the emulator draws
  without one. Not seen on a PC. If W218 sees it on a console, the upload in borealis's deko3d part must change.
- Extensions may ask for parts of Android that dexvm lacks. Each shows up only when one is used (six of the owner's did): the survey of W217 with
  the owner's store would find many at once.
- Of an animated page only the first picture shows (W307).
- After a pause, the strip goes on at the top of the page, not at the exact spot.
- Arabic, Hebrew and Indian scripts are boxes everywhere (W227).
- On a PC and in the emulator, Japanese, Chinese and Korean titles are boxes: our own font has none of them. A console has its own
  fonts for them (W218 checks it).
- No JPEG XL images. The survey counts who names them.
- No login in a browser ("via WebView"): left out in PLAN.md. The app says so.

## Questions for the owner

1. Do the screens look right? Pictures are in `build/screens` after `tools/test-screens.sh`.
2. What does W218 show? Its file says what to look at.
3. When should the repository go public? Planned: with 0.1, after a check of the name and the credits.
