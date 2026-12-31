# W218 The first run on a real Switch

Status: doing · Size: M · Needs: W209, W213, W214, W215, W217 · Who: Owner, on the console

## Goal

Everything the emulator can't prove, checked in one go on a complete app (D15).

## Do

- Install the release candidate and use it for an hour: add a store, install, browse, read pages and a strip, read
  without a network.
- Run the diagnostics screen: extensions, 200 scrambled pages, image decoding, 1,000 small writes.
- Sleep and wake while reading and while loading. Close and start it 10 times. Dock and undock.
- Start it from the Album as well.
- Pull the plug once while it writes (only with a backup of the card).
- Say whether the look is right (from W208), or what should change. Pictures: `desktop-pictures` under "PC tests" on GitHub's
  Actions page.
- Look at a Japanese, a Chinese and a Korean title: real letters, or boxes?
- The four test extensions on their live sites: A in the diagnostics (from W209).
- On a PC with your store's address: the survey of W217, and send its table. It asks only the store.
- Look at the 1,000 manga of W214 if your library is large: does scrolling stutter?
- Send the log, and crash reports if there are any.

## Not here

- Fixing what fails: W216.

## Done when

- [ ] Every row of the table "Needs a console" in PLAN.md says passed or failed, with its number.

## Good to know

- Expect a second and a third round. This is the first time that any of it meets real hardware.
- A test on a borrowed or second console earlier would lower the risk. Today's app is enough for that: **Settings > Version** opens the tests.

## Result

Under way. Seen so far, with 0.0.4 or 0.0.5:
- The app starts, connects over HTTPS, and installs an extension from a store.
- MangaDex refused the connection. Repaired in 0.0.6 (W223).
- A chapter on Comico.moe had pictures of an unknown format. AVIF shows since 0.0.7, and the log says what else it was (W224).
- A book on Sankaku Complex wants a login in a browser, which PLAN.md leaves out. The message says so since 0.0.7.
- Koakuma failed at every chapter: it asks Android about the device (`Resources.getConfiguration`), which dexvm couldn't answer. It can
  since 0.0.7, tested without the extension. It may ask for something else next.
- Many letters showed as boxes. Repaired in 0.0.8 (W227). The log names those that are left.
- J-Novel failed at every manga: no BLAKE2b-256 checksum. dexvm has all the usual checksums since 0.0.8, tested without the extension.
- Madokami wants a user name and password, and the message was a programmer's. It says in plain words where to enter them since 0.0.8.
  Nobody has tried it with an account.
- Alpha Manga failed at every page: it draws with a `RectF` that it changes, which dexvm couldn't. Since 0.0.8 it can, and most of the
  rest of drawing too (matrices, cropping, scaling), tested without the extension. The reader also shows now why a page failed.
- "The picture is too large": a picture could have 16,384 pixels on a side and 128 MB while it is decoded. Now 65,535 and 512 MB, except
  when started from the Album. The log names the size of what is still too large.
- NamiComi: kinds of data that an extension does not name went to an error, not to the default it gives. Fixed, tested without it.
- `ArrayDeque` had no `iterator`: Kotlin's and Java's are now lists with all that lists can do, and `LinkedList` is new.
- Hachirumi: "Key 1 - is missing in the map". It reads the number out of the chapter's name, and a dash stayed at the end of ours. Names
  are now trimmed as in Mihon. Tested without it.
- BookWalker: `encodeSerializableValue` was missing. It writes a format of its own, and the library's base class for that
  (`AbstractEncoder`) was empty. Complete since 0.0.8. The owner then met the next gap: `writeByte`, one of some forty calls of okio that
  were missing. They are there since 0.0.9, and so is the rest of reading such a format. Tested without the extension.
- Animated pages: a GIF showed its first picture, a WebP an error. Now both show the first; playing them is W307.
- Coomer ended the app, or loaded without end: its site sends the whole list at once, and the extension's memory was only cleaned up
  afterwards. With 200,000 invented entries on a PC it now needs 220 MB instead of 986, and 0.4 seconds instead of 3.3. If memory
  still runs short there is an error, and the app goes on (D37). Tested without the extension.
  The owner: the sources that failed before 0.0.8 work as expected. Coomer opens, but takes a while, and so does a manga with a lot in
  it. For W308: measure on a console which step takes the time (network, extension, our work, screen), and look at what Mihon and the
  extension do; the owner suspects that the site is asked in parts. The extension decides that, not us.
- A review found that this clean-up could throw away results that were still needed, so that lists came out wrong without a message, in
  extensions that use Kotlin's sequences or RxJava. Repaired in 0.0.9 (`crates/asobi-engine/tests/in_hand.rs`). Pages already sent to the
  reader also no longer count as the extension's memory.
- That crash left no report of ours, only Atmosphère's: running out of memory went past our handler. Now it leaves one, with the memory
  in use. Tried in the emulator (`EMULATOR_RUN=gives-up`). The log also names the memory in use while browsing, and when the space on
  the card is cleared.
- Asked for and done in 0.0.7: tabs in the title bar and the chapter in the button (W225), a limit for the space on the card (W226).
