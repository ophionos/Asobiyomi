# Decisions

Newest last. Change one only on purpose, and write down why.

**D1. A new app, not a fork.** (2026-12-30) Mihon's code is tied to Android. suwayomi-nx is good, but every feature assumes
a Suwayomi server. We follow Mihon's behaviour and reuse suwayomi-nx's reader later.

**D2. Extensions run unchanged, through dexvm.** (2026-12-30) Translating them would mean maintaining our own copy of about
1,800 extensions. Embedded Java also works on the Switch, but it is far heavier. dexvm is young, so:

**D3. Only `asobi-engine` may use dexvm.** (2026-12-30) The rest of the app sees a small typed API. If dexvm fails us,
one crate changes.

**D4. dexvm is a pinned copy in `vendor/`.** (2026-12-30) One user reported that its original repository had disappeared.
Updates are deliberate: compare, copy, run the tests, write it in CREDITS.md.

**D5. Clean up by memory used.** (2026-12-30) dexvm counted objects, not bytes. Measured on a PC: 150 rounds with one
scrambled 1114 x 1600 page each held 4.8 GB. With our change the same run peaked at 86 MB. `tests/memory.rs` guards this.

**D6. Rust core, C++ interface.** (2026-12-30) borealis already does controllers, touch and Switch-style menus, and the core
can be tested on a PC. The two meet at a C interface.

**D7. Rust's std through a custom target.** (2026-12-30) The official Switch target has no std, which dexvm needs.
`switch/env.sh` builds std from source with patched C types, a method taken from wotlk-nx. It needs a nightly compiler, so the
version is pinned.

**D8. Mihon's identifiers are kept exactly.** (2026-12-30) Source ids, and manga and chapter addresses, go into the library
unchanged. Backups depend on them.

**D9. No extension files in this repository.** (2026-12-30) Tests download four at a fixed commit and check them. The site
answers in `asobi-testsites` are invented.

**D10. Zeroes at the start of each thread's memory.** (2026-12-30) Ryubing 1.4.0 looks for a thread's name where official
games keep one. Homebrew keeps other data there, and our app sent the emulator into an endless loop. `tls_first.c` puts zeroes
in that place. The console doesn't need it; `check-nro.py` keeps it in order.

**D11. Test in an emulator on GitHub.** (2026-12-30) Ryubing runs our app without a screen, keys or firmware. It is downloaded
from its own server at a fixed version and checksum. It can't judge speed or memory limits: see D15.

**D12. The library follows Mihon's columns.** (2026-12-30) See docs/specs/library.md. It makes backups a translation of names
instead of a guess.

**D13. We check an extension's signature ourselves.** (2026-12-30) Android does this for Mihon. dexvm doesn't, and nothing else
on the Switch would. See docs/specs/extension-stores.md.

**D14. Documents that a new session can start from.** (2026-12-30, replaced by D39) STATUS.md says where we are, ROADMAP.md what there is to do,
one file for each item what done means. The idea comes from suwayomi-nx, whose code held up well in our review.

**D15. The console waits until 0.1.** (2026-12-30, owner) A real Switch isn't easy for the owner to set up now, so stage 2 is built
on the PC tests and the emulator. The price: a problem with speed, memory or sleep may show up late. So everything unproven is
listed in issue #3 with a stand-in, work keeps within fixed budgets, and #3 checks all of it before 0.1 is released.

**D16. Labels in JSON files, one folder for each language.** (2026-12-30, owner) English first. borealis reads this format itself, so
no other library is needed. The core sends codes, never sentences. See docs/specs/languages.md.

**D17. C++ has the `main`, and borealis draws with deko3d.** (2026-12-30) borealis expects to own the program, and linking the
core into it worked at the first try. borealis is xfangfang's version at a fixed commit, downloaded by CMake. deko3d and OpenGL
both work in the emulator. deko3d is the Switch's own way, and its file is 12 MB instead of 18 MB. OpenGL stays as a build option
(`ASOBI_OPENGL=ON`) until #3 has shown deko3d on a console.

**D18. The exception code is changed after linking.** (2026-12-30) GCC 15 puts instructions for newer processors into C++'s
exception code. The console skips them; Ryubing 1.4.0 stops with an error. `switch/patch-unwinder.py` replaces them with
instructions that do nothing. Remove it when the emulator knows them.

**D19. None of Nintendo's fonts in our files.** (2026-12-30) borealis's demo carries two. We copy only named files from it. On the
console the app uses the system's own font; on a PC, and in an emulator without firmware, Noto Sans. `check-nro.py` looks for
Nintendo's.

**D20. borealis without its two GPL files.** (2026-12-30) borealis is under Apache-2.0, but its pop-up messages
(`notification_manager`) are under the GPL. The build deletes both files after the download, uses an empty stand-in from
`app/replacements`, and stops if another file in borealis's own code names the GPL. Our own messages are in `app/replacements`.

**D21. SQLite with our own file code, and a second file for changes.** (2026-12-30) The Switch has no file locks and no mapped
files. So SQLite gets a small file layer of ours, and only the core's thread opens the database. A change first goes to the end of a
second file (`library.db-wal`), each part with a checksum, and counts as saved when the card has confirmed it. Both 200 kills in the
emulator and 3,000 simulated power cuts left it whole. The card's own faults are the rest: #3.

**D22. Our own curl, with our own certificates.** (2026-12-30) devkitPro's curl is from 2020 and asks the console's system for
certificates, so HTTPS would depend on the firmware and couldn't be tested in the emulator. We build a current curl with devkitPro's
mbedTLS, and bring Mozilla's list along. The price: a new list needs a new version of the app.

**D23. One thread for each open extension.** (2026-12-30) Two or three shared threads were planned. But then a site that never
answers would hold up any other extension on its thread. With its own thread it holds up nobody, its memory can be counted, and
closing it gives everything back. At most four are open.

**D24. A test script presses the buttons.** (2026-12-30) A file `script` in the app's folder presses, touches, types, waits for lines in
the log and asks for pictures. The same scripts walk through every screen on a PC and in the emulator. So "it works" can be repeated.

**D25. Actions are in the bar at the bottom.** (2026-12-30) As on the console's own screens: what a button does is written there, and
can be tapped. − opens the rest. No icons to guess.

**D26. One setting for how the console is held.** (2026-12-30) suwayomi-nx has one for pages and another for strips. Ours is the same
for both: people hold the console the way they hold it. Direction and fit can be chosen for one manga (`reader_flags`: bits 0-1
direction, 2-4 fit, 0 means "as in the settings").

**D27. libwebp from its authors.** (2026-12-30) devkitPro's version is from before the fix of CVE-2023-4863, and our images come from
strangers.

**D28. Unscrambled pages stay PNG.** (2026-12-30) Handing over bare pixels would save about 4 of 14 ms, and take about four times the
space on the card.

**D29. A moment before a thread's memory is freed.** (2026-12-30) In Ryubing an ended thread sometimes runs a little longer, and the
emulator crashed when its stack was already gone. `nx.c` waits 10 ms before. On a console it isn't needed and does no harm.

**D30. Each thread keeps a few free blocks of memory.** (2026-12-30) The Switch's C library has one lock for all memory. Four
extensions at work together, as in a search in all sources, waited for it most of the time: 50 seconds in the emulator, and 6 when they
took turns. With small blocks taken 32 at a time (`crates/asobi-engine/src/memory.rs`) they need 9 together. A thread keeps 1 MB at
most and gives it back when it ends. Taking turns was the other choice, but the interface needs that lock as well.

**D31. dexvm follows an extension's redirects, not curl.** (2026-12-30) A login often sets its cookie on the step that leads elsewhere,
and the next address wants it. curl showed us only the last step, so that cookie was lost. dexvm goes step by step like OkHttp. Pictures
and stores, which we fetch ourselves, still leave it to curl.

**D32. A chapter comes once, in a language the user chose.** (2026-12-30) MangaDex lists a chapter for each language and each group, up
to nine times in what we saw. "Start reading" opened a Ukrainian one, and the next chapter was the same one in Indonesian. Now the next
chapter is the next number, from the same group if it made it, else in the same language, else in a chosen one. The list still shows
all of them. Mihon has a setting for this that is off; we need none until someone misses it.

**D33. Our own mbedTLS, for TLS 1.3.** (2026-12-31) devkitPro's mbedTLS is 2.28, which ends at TLS 1.2. MangaDex refuses everything below
TLS 1.3, which the first run on a console showed. We build 3.6, the version with long support, which speaks both
(`switch/mbedtls.sh`). This changes D22's "with devkitPro's mbedTLS". Of its two licences we use Apache-2.0.

**D34. AVIF with libavif and dav1d.** (2026-12-31) More and more sites send AVIF. libavif comes from its authors, because devkitPro's is
from 2023 and our images come from strangers; dav1d, the part that does the work, is devkitPro's 1.5.0. It makes the app 0.8 MB larger.
A full page must be decoded at full size, unlike JPEG and WebP.

**D35. Our own fonts behind the console's.** (2026-12-31) The console's fonts have Latin, Japanese, Chinese and Korean letters. Signs,
emoji and Thai showed as boxes. Fonts of the Noto family fill that in, for 1.5 MB. The console's own still come first.

**D36. Only defects before 0.1.** (2026-12-31, the owner) Refinements of the screens wait for 0.2, or this version never ends. The owner
goes on using it and reports what fails; the planned week of daily use is dropped.

**D37. Extensions are cleaned up in the middle of a request too.** (2026-12-31) dexvm threw away unused objects only between requests.
One site sends its whole catalogue at once, and four million objects piled up until the console had no memory left. Now it also
cleans up while a request runs. Native code in dexvm holds objects that nobody else sees, so whatever was there when such code
calls the extension stays, except for the parts that say what they hold (JSON and coroutines, `run_open`). An extension that still needs more than
half of all memory gets an error, and the app goes on.

**D38. `zip` stays at 8.6 for now.** (2026-12-31) Seven holes are known in it (RUSTSEC-2026-0367 to 0369 and 0545 to 0548), repaired in 9.
None is in a part we use: they are about unpacking to a disk, reading as a stream, encryption, and old kinds of compression. We read APKs
from memory, and single pages from the reader's own files (#16), with "deflate" only. Version 9 doesn't compile for the Switch, whose `libc` lacks two names it wants. Downloads (#8) will
write zip files: look at this again then.

**D39. Work is on GitHub, knowledge is in `docs/`.** (2026-12-31, owner) Issues say what there is to do, milestones in which version,
and pull requests what was done and tested. Before, a status note, a roadmap and a file for each work item said it, and all had to be kept
in step by hand. `docs/` keeps what stays true: how the app is built, why, and how to test it. Before this change, work items were called
W101 to W405. Old commit messages still use those names.

**D40. The logo is a D-pad あ in a ring.** (2026-12-31, the owner) Suwayomi and Mihon use the first letters of their names in a ring.
Ours is あ, the "a" of *asobi* (play), and its cross is a controller's D-pad. Yellow, because the others are teal and blue; no red, which
is Nintendo's. The drawing is our own, not a font's letter. It lives in `app/icon`; where it is tiny, the ring may be left out. After a
change of `asobiyomi.svg`, make the JPEG again: render it in a browser at 1024 by 1024, shrink it to 256, and save it as a baseline
JPEG without transparency.

**D41. Tests run only for what changed.** (2026-12-31, owner) A run takes about 17 minutes, ran twice for each push to a pull request, and
ran for documents too. Now it runs once, and `tools/tests-needed.sh` leaves out what a change can't break. It looks at the whole pull
request, not at the last push, and runs everything for a file it doesn't know: a test too many costs minutes, one too few hides a mistake.

**D42. The finished list is kept, not the site's answer.** (2026-12-31) Mihon keeps up to 5 MB of what sites answered. Measured with an
invented list of 18,000 manga, the extension needed 2 seconds on a PC to make the list out of the answer, and our own work 0.1. So we
keep what comes out: which manga are on which page of a list, for an hour, or ten minutes for what is new. A new first page ends the
pages behind it, because they moved. Another version or other settings of the extension, another search and other filters are another list.
A manga's source is asked when something is missing, after a day, or on Refresh.

**D43. Compiled code comes from a cache that goes by content.** (2026-12-31) `sccache` keeps what was compiled, by what is in the files and
the compiler's settings. GitHub's cache of cargo's `target` folder helped only with downloaded libraries, and C++ had none. Giving files their old
dates back, so that cargo and ninja skip them, was turned down: a wrong date would leave old code in the app without a word. The Switch
build unpacks curl and mbedTLS in folders with fixed names, so the same source gives the same `asobiyomi.nro`, byte for byte.

**D44. The library asks for new chapters only when told.** (2026-12-31) The Switch runs one program at a time, so nothing happens in the
background, and an update at each start would keep the user's sites and battery busy. A button starts it; a setting does at each
start. Three extensions are asked at once, so that one thread stays for whoever is reading, and each gets one question at a time: a
manga opened meanwhile waits for one answer at most. A site that failed three times in a row isn't asked again in that
update. Finished series are left out, unless chosen; Mihon leaves out more (what wasn't started, or has unread chapters), which surprises people.
A manga's first list of chapters is not news. If a chapter only moved to another address, it isn't new either.

**D45. Empty borders are found on the decoded page.** (2026-12-31) A line of pixels is empty when it is white or black from one end to the
other, except for specks. What is left is drawn bigger, and the page is then decoded once more with enough pixels. The page is never cut to less than a
quarter of its width or height, and not at all as a long strip or as halves of a double page.

**D46. Two pages side by side go by simple rules.** (2026-12-31) The first page is the cover and stands alone, then two at a time; a double page stands
alone too. Only when the screen is wide and pages fit as a whole. The second page is waited for, so that nothing jumps, unless
it failed. Where someone goes back over a double page, or opens a chapter in its middle, the pairs may be others than going forward: every page is still shown.

**D47. A page is loaded in three steps.** (2026-12-31) An extension runs on one thread and waited there for each picture, so pages came
one by one. Now it says what it would request (the call ends at that point, unnoticed by the extension's code), a thread of ours
fetches it, and the extension runs again with the answer and finishes the picture. Its limit of requests per second counts the first run
only. If the second run asks for another address, the picture comes from that one, and the source loads one by one from then on.
Which page is next is decided in one place, `crates/asobi-core/src/page_loads.rs`. HTTP/2 stays out: each thread has its own connection, so
it could only help with a shared one, and a trial with 20 comic pages varied more from run to run than between the two.

**D48. A download is one `.cbz` file.** (2026-12-31) That is a zip of the pictures as the site sent them, with a small file that says what
they are: Mihon writes the same, and any reader opens it. One file for a chapter is also far quicker on the SD card than a folder of pages.
Pages are gathered in a folder of their own, so a download that was cut short goes on where it stopped, and only a whole
chapter gets its name. One chapter is fetched at a time, its pages several at once (D47), and the page someone reads goes first. When the
space that was allowed is used up (5 GB unless chosen), downloads stop and say so: nothing that was downloaded is ever removed by
itself, unless the setting for chapters that were read is on. The pictures are stored without compression, so the holes known in `zip` (D38) still
don't concern us. While something is fetched, the console doesn't fall asleep by itself.

**D49. Two settings for how manga are shown, as in Mihon.** (2026-12-31) Compact grid, comfortable grid or list: one choice for the library, one
shared by all sources. Mihon keeps them apart too. It starts with the compact grid; we start with the comfortable one, which was the only
one until now, so an update changes nobody's screen. The search in all sources keeps its rows, because Mihon gives no choice there either.

**D50. One accent color, and it is the blue.** (2026-12-31, owner asked for one; the color is our choice) borealis marks what is chosen in blue and the
focus in cyan, or mint and cyan in the dark, and our tags had a third color. Now the open tab, the focus, the main button and the unread count
share one: a strong blue on light, a pale one on dark, so that both can be read. Neutral tags ("In library") stay dark. The logo keeps its yellow (D40).

**D51. + always asks before it closes the app.** (2026-12-31, the owner) borealis can close the app at once with + on every screen, and 0.1 did,
even in the middle of a page. One slip ended reading, and stopped downloads until the next start. Now one question stands before it everywhere,
also over menus and other questions, and Cancel is chosen first. B on the first screen asks the same one.

**D52. In the reader's menu, buttons have new jobs instead of a focus.** (2026-12-31) L and R go to the chapter beside, left and right move the slider, X
is the bookmark, and each button on the screen shows its own. Held upright, a focus would have to move the other way than borealis moves
it, and this is one press instead of several. The slider opens its page once it has rested for a moment, so that the pages it
passes aren't asked of the site. A chapter that is left through the menu doesn't count as read, and the other one opens where it was left.
