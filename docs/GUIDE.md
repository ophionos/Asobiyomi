# User guide

For version 0.1. Asobiyomi reads manga from the sources you add. It brings none along.

## Install and start

1. You need a Switch that runs homebrew with Atmosphère.
2. Copy `asobiyomi.nro` to the folder `switch` on the SD card.
3. Hold **R** while you start any game. This opens the Homebrew Menu with all of the console's memory. Start Asobiyomi there.

From the Album it starts too, but gets little memory and may close by itself. The app tells you when that is so.

## First steps

1. **Extensions > − > Stores > Add**: type the address of an extension store. Use only one that you trust: its extensions run in the
   app, and they see what you type into their settings.
2. **Extensions**: press A on an extension to install it. The app installs it only if the store's key signed it.
3. **Browse**: open a source, then a manga. **X** puts it in your library.

Nothing in the list? Under **−** choose the languages you read.

## Buttons

The bar at the bottom shows what each button does. B goes back, + closes the app, − opens more. By touch, tap the same things. In a long
list, ZL and ZR go a screenful up or down.

While reading:

| Button | Pages | Long strip |
|---|---|---|
| A | Menu | Menu |
| Left and right, L and R | Turn the page | A step up or down |
| ZL and ZR | Zoom out and in | Zoom out and in |
| Right stick | Move a zoomed page | Scroll |
| Y | Hold the console sideways | The same |
| Touch | Sides turn, the middle opens the menu, two fingers zoom | Drag, or tap at the top or bottom; two fingers zoom |

The app picks pages or a strip by the shape of the pages. The reading settings change it for one manga, or for all of them in
**Settings**.

## Your data

Everything is in `switch/asobiyomi` on the SD card. The library is `library.db`: copy it while the app is closed to keep a backup.
Deleting the folder removes everything.

## When something goes wrong

| Message or problem | Try |
|---|---|
| The source needs your user name and password | Open the source, press − (More), then "Settings of this source". Enter them there |
| The site wants you to log in with a browser | The app can't do this yet. Use another source, or a manga there that needs no account |
| The site wants to check your browser | The app can't do this yet. Use another source |
| A new chapter or manga is missing | The app asks a site again only after a while: a day for a manga, up to an hour for a list. In a manga press − (More), then "Refresh"; in a source − (More), then "Load again" |
| Site errors | Wait, or look for an update of the extension |
| Secure connections don't work | Set the console's date and time |
| The app crashed | [Report it](https://github.com/ophionos/Asobiyomi/issues/new/choose), with `crash-last.txt` and `log.txt` from the app's folder. They name the extensions and manga you opened, and everyone can read a report: take out what you don't want to show |
| It crashes at every start | After two times it clears its stored pictures and offers to reset the settings. The library stays |

Not there yet: downloads, automatic updates of the library, categories, backups from Mihon, tracking.
