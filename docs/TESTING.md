# Testing

| Layer | Finds | When |
|---|---|---|
| PC tests | Wrong results, memory growth | every pull request that touches them |
| Desktop app | A screen that doesn't open, wrong labels | every pull request that touches it |
| Emulator | Start-up, crashes, files, closing | after each build of `main`, and when a branch asks for it |
| A real Switch | Real speed, memory, network, sleep | reports from several consoles, before 1.0 (#13) |

An emulator's speed and memory say nothing about the console's.

On GitHub, `tools/tests-needed.sh` picks the tests from the files a pull request changes: documents need none of the long ones. The same
happens once more on `main` after a merge. A branch without a pull request: **Actions > PC tests > Run workflow**, which runs all.
A new folder or tool runs everything until it has a line in that script.

## The PC tests

`crates/asobi-engine/tests` runs four real extensions on invented site answers: plain HTML (MangaPill), the Madara template
(Mangasushi), a JSON API (MangaDex) and scrambled images (Shonen Jump+). They prove that the extensions' own code runs. They
don't prove that the live sites still answer that way. `crates/asobi-core` checks requests, events, cancelling, closing and
the extensions' threads, `crates/asobi-db` the library and power cuts, and `crates/asobi-net` the network against a server that
misbehaves.

## The desktop app

`tools/build-desktop.sh` builds the same app for Linux, and `tools/test-desktop.sh` starts it on a virtual screen, reads the
text in a picture of it, closes it with + and Exit, and starts it 20 times. GitHub does both for a pull request that touches the app or the core, and keeps the pictures.

To use it: `cd build/desktop && ./asobiyomi`. Arrows, Enter and Escape work, and the keys `=` `-` `X` `Y` are the buttons
+ − X Y, and `Q` `E` `1` `3` are L R ZL ZR. It writes in `asobiyomi-data` there, or in the folder named by `ASOBIYOMI_DIR`. It uses your real network.

## Walking through the screens

`tools/test-screens.sh` runs the scripts in `tests/screens` on the desktop app: an invented store, invented sites, every screen, with
pictures in `build/screens` (`DARK=1` for the dark look). Scripts run side by side, and what each one left is in `build/screens/data`. The whole
walk takes about 10 minutes on a machine like GitHub's, and half of that in two halves. `SHARE=1/2` and `SHARE=2/2` in front run one half each, as two of GitHub's machines do, and `SHARE=few` the
important ones, as for a draft. Most scripts start from a library that `make-read-library` prepares: when 01 or 02 leave something else,
the walk fails and says what to change there. Put something long in a script of its own, so that no other script waits for it.
`EMULATOR_RUN=screens tools/run-emulator.sh` runs the same ones in the
emulator, and `EMULATOR_SCRIPTS` chooses some. `app/src/script.hpp` lists the steps. A script's comments prepare its run:

`12-big` opens a list of 18,000 manga and a manga with 5,000 chapters, and fails if an answer keeps the interface busy.
`11-awkward` uses content like that of real sites. To see it with real pages, put some in a folder outside the repository and run
`ASOBI_PAGES=/that/folder tools/test-screens.sh tests/screens/01* tests/screens/02* tests/screens/11*`.

| Comment | Means |
|---|---|
| `# after 02-reading` | Goes on with a copy of what that script left. Without it the data start empty |
| `# also for drafts` | One of the few that a draft pull request runs |
| `# alone` | Runs with nothing beside it, because it measures how smooth the app is |
| `# offline`, `# slow` | No network, or 5 seconds for each answer |
| `# not in the log: words` | The run fails if they are in `log.txt`. One line for each. Only checked on a PC |
| `# local files` | Manga in the folder for the reader's own files (`tools/make-local-files.py`) |
| `# wide borders` | One manga there, a strip whose pages have empty borders |
| `# gone: path` | That file or folder in the app's folder was deleted |
| `# backup-look 300` | The app looks after 300 ms, and again and again, whether an automatic backup is due, not after a minute. With a large number: not while the script runs |
| `# update-look 300` | The same for an automatic check for new chapters |
| `# two groups` | Two groups made the chapters, each every other one |
| `# awkward` | Content like that of real sites |
| `# big` | Very long lists (`12-big`) |
| `# behind 2` | Every manga that was opened is in the library, without its two newest chapters |
| `# weekly` | They are in the library too, and a chapter comes each week |
| `# nothing kept` | The pages that other scripts left are gone |
| `# newer` | The store has newer extensions |
| `# login` | One site asks for a login |
| `# a picture` | `Mine.jpg` is in the folder for saved pictures |
| `# mihon backup` | The invented backup that Mihon made is on the card, and no other |
| `# library 1000` | So many invented manga in the library. `# library 3 Title`: they are called "Title 0" and so on, as at the invented sites |
| `# from 0.1` | A library as version 0.1 left it |
| `# only on a PC` | The emulator skips it: it passes no mouse on and has no browser |
| `# only in the emulator` | A PC skips it |
| `# in the hand` | The emulator holds the console in the hand. Otherwise it stands in its dock, where the reader can't be turned |
| `# release 99.1.0` | An invented release of the app (`tools/make-release.py`), and an invented file that the app takes for its own |
| `# crashed`, `# crashed often` | The last run crashed, or the last two ended early |

## The cache of compiled code

Compiled code comes from a cache (`sccache`) when the same code was compiled before, also after a fresh clone. It goes by what is in the
files, so a change is never missed (D43). `ASOBI_CACHE=no` in front of a build does without.

- For a PC: `tools/compiler-cache.sh`, used when `sccache` is installed (`apt install sccache`). Tests by hand: `source tools/compiler-cache.sh` first.
- For the Switch: `switch/sccache.sh` downloads its own. The cache is in `switch/.build/sccache-results`: keep it when you delete the rest.
- GitHub keeps one for each job, and starts from the newest one of the branch or of `main`.

## The console's browser

**Settings > Developer** has the switch for step 1 (#29). Chromium NX needs none. An emulator has no such browser. Hold R while starting a game, and open Asobiyomi from there.

1. In a source that needs a login: − (More), "Open the web page", A. Log in, then press "Done" on the page. The source must know you now.
2. Open Asobiyomi from the Album. In a chapter's menu: "Open the web page". The screen shows only the code. Read it with a phone.

With Chromium NX installed as the guide says (#156), and Asobiyomi opened from a game:

3. In a chapter's menu: "Open the web page", "Open it in Chromium NX". Asobiyomi closes, and Chromium NX opens that page. Does a video play?
4. The same in a source that needs a login. Log in, close Chromium NX with its menu, start Asobiyomi. It says that it took over the login, and the
   source knows you.
5. Open Asobiyomi from the Album, and do step 3: the screen says to start Chromium NX from the HOME menu. It opens the page.

If the browser never closes, press HOME and close the game. `log.txt` says what the browser answered, without addresses.

## Backups

`tools/mihon-backup/run.sh` asks Mihon's own code whether it reads our backups as we meant them (docs/specs/backups.md). By hand, half a
minute, needs Java. The Rust tests cover the other direction, with a file that this script made.

## After changing a library

`tools/notices.py` writes the notices that the app shows. GitHub fails if they don't fit `switch/core/Cargo.lock`. A C or C++ library's
notice goes into `tools/notices` by hand.

## The app's files and the diagnostics

SD card layout:

```
/switch/asobiyomi.nro
/switch/asobiyomi/extensions/*.apk    you add these
/switch/asobiyomi/out/                the images the diagnostics fetched
/switch/asobiyomi/log.txt             every run, added at the end. When it is too long, it becomes log-before.txt
/switch/asobiyomi/library.db          the library, with library.db-wal while the app runs
/switch/asobiyomi/cookies.json        what sites asked us to remember: also logins
/switch/asobiyomi/accounts.json       logins at tracking services. Never send this file to anyone
/switch/asobiyomi/settings.json       the settings, and when the app last made a backup or checked for new chapters
/switch/asobiyomi/stores.json         the extension stores
/switch/asobiyomi/downloads/          downloaded chapters
/switch/asobiyomi/local/              the reader's own files
/switch/asobiyomi/pictures/           saved pages
/switch/asobiyomi/own-covers/         covers that the reader chose
/switch/asobiyomi/backups/            backups, and those to restore
/switch/asobiyomi/cache/              covers, pages and lists. May be deleted
/switch/asobiyomi/network.json        optional: {"proxy": "http://address:port", "certificates": "file.pem"}
/switch/asobiyomi/test-sites          optional folder: invented answers instead of the network. With an invented
                                      store in it (`make-test-store`), add https://store.example/repo.json.
                                      A file `offline` or `slow` in it cuts or slows that network. `slow` may hold milliseconds
/switch/asobiyomi/script              optional: presses buttons by itself, see "Walking through the screens"
/switch/asobiyomi/benchmark-*.txt     results of the benchmarks
/switch/asobiyomi/crash-last.txt      a report, if the app crashed
/switch/asobiyomi/autorun             optional: "tests" runs the offline tests and the benchmarks, and closes, "start" closes at once
```

## Benchmarks and tests on a console

**Settings > Developer > Benchmarks and tests**. A is the one that matters:

1. Start the app over a game: hold **R** on a game to open the Homebrew Menu. Use the app a little first: read a chapter, open the library.
   The report also takes the last times from `log.txt`.
2. Press **A**, "Measure everything", and leave the console alone for a few minutes. It needs about 400 MB on the card for a moment, no
   network and no extension. At the end, pages and covers run over the screen by themselves.
3. Send `switch/asobiyomi/benchmark-DATE-TIME.txt`. Without taking the card out: press −, and scan the codes with a phone, or take a
   picture of each page of the report (ZR goes to the next one).
4. Once in the hand and once in the dock, and if you can once from the Album, where memory is short.

| In the report | Says |
|---|---|
| First lines | Date, firmware, dock or hand, the processor's measured speed, version, memory |
| card, database | The card's own speed, and how long a small change is until it is safe |
| library | An invented one of 1,000 manga with 54,950 chapters: restored, listed, searched, marked, read for a backup |
| rar, 7z, cbz | The same pages in each kind of file: the first, the speed of the others, and a jump to the last |
| your ... | The library, the downloads, and one local file of each kind (`switch/asobiyomi/local`): only counts, sizes and times |
| an extension | How long the first four take to start |
| earlier | The last times in `log.txt`: turning pages, lists, looking for downloads |
| decoding, grayscale, borders, animated | On the threads that the reader uses |
| drawing | Frames of two seconds each. 16.7 ms is smooth. "Handed over": how long the interface waits for the graphics chip for one picture |

No names of manga, sources, extensions or files are in it. The user's library is only read. What was made for it, in `out/benchmark`, is removed.
One that can't be measured is a line with FAILED, and the others go on. New work that could be slow gets a line in
`crates/asobi-core/src/benchmark.rs` or `app/src/benchmark.cpp`. Its invented pages come from `tools/make-benchmark-files.py`.

| Other buttons | Do |
|---|---|
| L | Every extension that is installed, on its real site. Files that were only copied are left out until the user allows them |
| X | The four test extensions on built-in answers, no network. Others fail here |
| Y | 200 scrambled pages, to check speed and memory. Needs the Shonen Jump+ extension |
| R | Checks a test database, then changes it until you stop it. Pull the plug, start again, press R: it must say "undamaged" |
| B | Back, and stops the test |

The four files from `tools/fetch-fixtures.sh` work with every button. Results of these are in `log.txt`, and pictures in `out/`. If the app closes
with an error, also send the newest file in `/atmosphere/crash_reports/`.

## Emulator

`tools/run-emulator.sh` runs the app in [Ryubing](https://ryujinx.app) 1.4.0 on a virtual screen, without keys or firmware. By
default it runs the offline tests and the benchmarks, and checks the log, the screen and the unscrambled picture. No site is
contacted. `EMULATOR_RUN` chooses something else:

| Value | Does | Takes |
|---|---|---|
| `starts` | Checks the first screen and presses + on it, 20 times in a row | 5 min |
| `kills` | Kills the app at a random moment while it changes a database, 200 times, and checks the database each time | 25 min |
| `gives-up` | Makes the app give up in two ways, one of them without memory, and expects a crash report of both | 1 min |
| `network` | The four extensions over real HTTPS, against `tools/test-proxy.py` on the same machine. One accepts only TLS 1.3, one has a wrong certificate | 1 min |
| `screens` | Walks through every screen (`tests/screens`) and takes pictures. Times of frames are only checked on a PC | 65 min |
| `update` | The app replaces itself by an invented release, once to the end, and is killed while it fetches, before it closes and at each step of the swap. Each time it must start again | 6 min |
| `live` | The four extensions on their real sites. By hand only: they are other people's servers | 1 min |

- On GitHub: put `[emulator]` in a commit message, `[kills]` or `[live]` for those. It takes the newest `asobiyomi.nro` of the branch. With
  `[nro] [emulator]` the app is built first. It also runs after each build of `main`, which there is every night that `main` changed, and from the Actions page.
- On a Linux PC: `tools/run-emulator.sh build/switch/asobiyomi.nro build/switch/asobiyomi.elf`. The second file is optional and
  turns crash addresses into function names.
- By hand on any PC: open the `.nro` in Ryubing. Its SD card is the `sdcard` folder in the emulator's own folder.

Its times are not the console's: the emulator translates the program while it runs. HTTPS works, because
the app brings its own certificates (D22). Without firmware there are no system fonts: the text is in our own font, and so are the pictures of the buttons.

Ryubing itself crashes in about one of twelve runs while an app closes its window, also when nothing is going on: 2 of 21 quiet runs and
3 of 36 busy ones. The check says so when it happens, and doesn't count it against the app.

## On a cloud machine

Checked on 2026-12-30 on the machine Claude works on. Everything above works there, without waiting for GitHub:

| What | Result |
|---|---|
| devkitPro's Docker image | Works: downloads in 22 s. Start Docker first: `dockerd > /tmp/dockerd.log 2>&1 &` |
| Building the Switch app | Works: `switch/build-in-docker.sh`. About 4 minutes with an empty cache, under 1 minute after that |
| The emulator | Works: 2.5 minutes for the tests, 4 to 6 minutes for 20 starts. It draws in software: there is no graphics chip |
| The desktop app | Works: 3 minutes to build with an empty cache, 20 s with a full one, 16 s to test |

A new machine needs this first:

- Network: the environment must allow `git.ryujinx.app`, or the emulator can't be downloaded. The build itself needs none of
  devkitPro's servers.
- Rust: `rustup toolchain install nightly-2026-07-02 --profile minimal --component rust-src`. The image has none, so the build
  borrows the machine's.
- Packages, after `apt-get update`: those that `pc.yml` and `emulator.yml` in `.github/workflows` install.
- Its network reaches only MangaDex's lists, not its pictures: `EMULATOR_RUN=live EMULATOR_ONLY=mangadex` gets as far as "popular".
- The emulator refuses to run as root, which is the user there. The script makes an ordinary user, `asobi-emulator`, for it.
- `EMULATOR_DIR` names another folder for the emulator, so that two runs can go on side by side.
