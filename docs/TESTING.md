# Testing

| Layer | Finds | When |
|---|---|---|
| PC tests | Wrong results, memory growth | every push |
| Emulator | Start-up, crashes, files | before trying it on the console |
| Your Switch | Real speed, memory, network, sleep | before a stage is called done |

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

[Ryubing](https://ryujinx.app) opens `.nro` files directly. Other homebrew projects run it without keys or firmware. Put the
files in its virtual SD card (File > Open Ryujinx Folder, then `sdcard`), and add an empty file named `autorun` for a run
without a controller. HTTPS may not work there, because the certificates come with the firmware: use X, not A.

This has not been tried with this app yet.
