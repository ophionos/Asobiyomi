# Testing

| Layer | Finds | When |
|---|---|---|
| PC tests | Wrong results, memory growth | every push |
| Desktop app | A screen that doesn't open, wrong labels | every push |
| Emulator | Start-up, crashes, files, closing | for every work item that touches the app |
| A real Switch | Real speed, memory, network, sleep | at 0.1 (W218, D15) |

An emulator's speed and memory say nothing about the console's.

## The PC tests

`crates/asobi-engine/tests` runs four real extensions on invented site answers: plain HTML (MangaPill), the Madara template
(Mangasushi), a JSON API (MangaDex) and scrambled images (Shonen Jump+). They prove that the extensions' own code runs. They
don't prove that the live sites still answer that way. `crates/asobi-core` checks requests, events, cancelling, closing and
the extensions' threads, `crates/asobi-db` the library and power cuts, and `crates/asobi-net` the network against a server that
misbehaves.

## The desktop app

`tools/build-desktop.sh` builds the same app for Linux, and `tools/test-desktop.sh` starts it on a virtual screen, reads the
text in a picture of it, closes it, and starts it 20 times. GitHub does both after each push and keeps the pictures.

To use it: `cd build/desktop && ./asobiyomi`. Arrows, Enter and Escape work, and the keys `=` `-` `X` `Y` are the buttons
+ − X Y. It writes in `asobiyomi-data` there, or in the folder named by `ASOBIYOMI_DIR`. It uses your real network.

## The app's files and the diagnostics

SD card layout:

```
/switch/asobiyomi.nro
/switch/asobiyomi/extensions/*.apk    you add these
/switch/asobiyomi/out/                the images the diagnostics fetched
/switch/asobiyomi/log.txt             every run, added at the end
/switch/asobiyomi/library.db          the library, with library.db-wal while the app runs
/switch/asobiyomi/cookies.json        what sites asked us to remember
/switch/asobiyomi/network.json        optional: {"proxy": "http://address:port", "certificates": "file.pem"}
/switch/asobiyomi/test-sites          optional folder: invented answers instead of the network. With an invented
                                      store in it (`make-test-store`), add https://store.example/repo.json
/switch/asobiyomi/autorun             optional: "tests" runs the offline tests and closes, "start" closes at once
```

**−** on the first screen opens the diagnostics. The bar at the bottom doesn't mention it.

| Button | Does |
|---|---|
| A | Every extension on its real site |
| X | The four test extensions on built-in answers, no network. Others fail here |
| Y | 200 scrambled pages, to check speed and memory. Needs the Shonen Jump+ extension |
| L | 1,000 small changes to a database, timed |
| R | Checks a test database, then changes it until you stop it. Pull the plug, start again, press R: it must say "undamaged" |
| B | Back, and stops the test |
| + | Quits |

The four files from `tools/fetch-fixtures.sh` work with every button.

On the console: hold **R** on a game to open the Homebrew Menu. Run X first, then Y, then A. Look at the pictures in `out/`,
then send `log.txt`. If the app closes with an error, also send the newest file in `/atmosphere/crash_reports/`.

## Emulator

`tools/run-emulator.sh` runs the app in [Ryubing](https://ryujinx.app) 1.4.0 on a virtual screen, without keys or firmware. By
default it runs the offline tests in the diagnostics, and checks the log, the screen and the unscrambled picture. No site is
contacted. `EMULATOR_RUN` chooses something else:

| Value | Does | Takes |
|---|---|---|
| `starts` | Checks the first screen and presses + on it, 20 times in a row | 5 min |
| `kills` | Kills the app at a random moment while it changes a database, 200 times, and checks the database each time | 25 min |
| `network` | The four extensions over real HTTPS, against `tools/test-proxy.py` on the same machine | 1 min |
| `live` | The four extensions on their real sites. By hand only: they are other people's servers | 1 min |

- On GitHub: put `[emulator]` in a commit message, `[kills]` or `[live]` for those. It takes the newest `asobiyomi.nro` of the branch, so build that first
  (`[nro]`). Once the workflow is on `main`, it also runs after every Switch build and from the Actions page.
- On a Linux PC: `tools/run-emulator.sh build/switch/asobiyomi.nro build/switch/asobiyomi.elf`. The second file is optional and
  turns crash addresses into function names.
- By hand on any PC: open the `.nro` in Ryubing. Its SD card is the `sdcard` folder in the emulator's own folder.

Its times are not the console's: the emulator translates the program while it runs. HTTPS works, because
the app brings its own certificates (D22). Without firmware there are no system fonts: the text is in our own font, and the pictures of the buttons are missing or wrong.

## On Claude's cloud machine

Checked on 2026-12-30. Everything above works there, without waiting for GitHub:

| What | Result |
|---|---|
| devkitPro's Docker image | Works: downloads in 22 s. Start Docker first: `dockerd > /tmp/dockerd.log 2>&1 &` |
| Building the Switch app | Works: `switch/build-in-docker.sh`. About 2 minutes the first time, under 1 minute after that |
| The emulator | Works: 2.5 minutes for the tests, 4 to 6 minutes for 20 starts. It draws in software: there is no graphics chip |
| The desktop app | Works: 1 minute to build, 16 s to test |

A new machine needs this first:

- Network: the environment must allow `git.ryujinx.app`, or the emulator can't be downloaded. The owner allowed it on 2026-12-30,
  with `ryujinx.app`, `apt.devkitpro.org` and `pkg.devkitpro.org`. The build itself needs none of devkitPro's servers.
- Rust: `rustup toolchain install nightly-2026-07-02 --profile minimal --component rust-src`. The image has none, so the build
  borrows the machine's.
- Packages, after `apt-get update`: those that `pc.yml` and `emulator.yml` in `.github/workflows` install.
- Its network may not reach manga sites, so `live` doesn't work there.
- The emulator refuses to run as root, which Claude is there. The script makes an ordinary user, `asobi-emulator`, for it.
- `EMULATOR_DIR` names another folder for the emulator, so that two runs can go on side by side.
