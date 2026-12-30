# Testing

| Layer | Finds | When |
|---|---|---|
| PC tests | Wrong results, memory growth | every push |
| Emulator | Start-up, crashes, files | for every work item that touches the app |
| A real Switch | Real speed, memory, network, sleep | at 0.1 (W218, D15) |

An emulator's speed and memory say nothing about the console's.

## The PC tests

`crates/asobi-engine/tests` runs four real extensions on invented site answers: plain HTML (MangaPill), the Madara template
(Mangasushi), a JSON API (MangaDex) and scrambled images (Shonen Jump+). They prove that the extensions' own code runs. They
don't prove that the live sites still answer that way.

## The test app

SD card layout:

```
/switch/asobiyomi-test.nro
/switch/asobiyomi/extensions/*.apk    you add these
/switch/asobiyomi/out/                the images it fetched
/switch/asobiyomi/log.txt             every run, added at the end
/switch/asobiyomi/autorun             optional: run the offline tests and close
```

| Button | Does |
|---|---|
| A | Every extension on its real site |
| X | The four test extensions on built-in answers, no network. Others fail here |
| Y | 200 scrambled pages, to check speed and memory. Needs the Shonen Jump+ extension |
| + | Quits |

The four files from `tools/fetch-fixtures.sh` work with every button.

On the console: hold **R** on a game to open the Homebrew Menu. Run X first, then Y, then A. Look at the pictures in `out/`,
then send `log.txt`. If the app closes with an error, also send the newest file in `/atmosphere/crash_reports/`.

## Emulator

`tools/run-emulator.sh` runs the app in [Ryubing](https://ryujinx.app) 1.4.0 without a screen, keys or firmware. It uses the
offline tests, so no site is contacted, and checks the log and the unscrambled picture.

- On GitHub: put `[emulator]` in a commit message. It takes the newest `asobiyomi-test.nro` of the branch, so build that first
  (`[nro]`). Once the workflow is on `main`, it also runs after every Switch build and from the Actions page.
- On a Linux PC: `tools/run-emulator.sh asobiyomi-test.nro asobiyomi-test.elf`. The second file is optional and turns crash
  addresses into function names.
- By hand on any PC: open the `.nro` in Ryubing. Its SD card is the `sdcard` folder in the emulator's own folder.

Its times are not the console's: the emulator translates the program while it runs. HTTPS needs the certificates from a
console's firmware, so button A won't work there without it.
