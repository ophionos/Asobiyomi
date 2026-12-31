# Compared with Mihon

What Mihon 0.21.3 can do, what we have, and when the rest comes. Read from both programs' code on 2026-12-31, not from using them side
by side. Mihon is under Apache-2.0: we may take over ideas and code, code with a line in CREDITS.md.

**How we choose.** What people do every day comes first. We take Mihon's way where it fits, and our own where an Android phone and a
console differ: a controller, a large screen, one program at a time, and an SD card.

## Speed

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Pages fetched at once | 3, then up to 5, the page on screen first | 1 for each source | Done: the same as Mihon (W310) |
| How far ahead | The whole chapter, then the next one | 3 pages, then 2 of the next chapter | Done: 15 pages, then 2 of the next chapter (W310) |
| A chapter's list of pages | Kept on disk when the chapter closes | The last 20, until the app closes | Done: on the card, with the pages (W310) |
| Answers of sites | 5 MB on disk | 8 MB in memory, until the extension closes | W308 |
| A manga that was open before | Shows what is stored; asks the site only when told, or if something is missing | Shows what is stored, but **asks the site at each visit** | W308 |
| Library updates | 5 sources at once, the one with the most manga first, one manga at a time in each | None yet | W303, with at most 4 |
| Search in all sources | 5 at once | 4 at once | - |
| Downloads | 5 sources and 5 pages at once | None yet | W301, after W310 |
| Library's counts | Counted at each look | Kept up to date by the database (W203) | Ours should be faster |
| HTTP/2 | Yes | No: curl is built without it | Left out: a trial showed no clear gain (D38) |

The first row matters most. With an invented site that takes half a second for a picture, 20 pages took 10.1 seconds in 0.1, and take 2.5
now (on a PC).

## Reading

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Pages, long strip, direction, page size, zoom, background, split double pages | Yes | Yes | - |
| Bookmarks | Yes | Stored, no button | W311 |
| Skip chapters that are read, hidden, or there twice | Three settings | Twice: always (D32) | W311 for the others |
| Reading one version marks the others as read | A setting | No | W311 |
| Cut off empty borders | Yes | No | W311 |
| Darker than the console allows, colour filter, grey | Yes | No | W311: darker. The rest when someone asks |
| Two pages side by side | Not in 0.21.3; in its unreleased code | No | W311: a wide screen is where it helps most |
| Turning pages by touch zones | Five layouts | One | When someone asks |
| Save or share a page | Yes | No | Later; the console has its own screenshots |
| Animated pages | Yes | The first picture only | W307 |
| Volume keys, notch, flash for e-paper screens | Yes | - | Never: not on a Switch |

## Library and manga

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Sort, search | Yes | Yes | - |
| Filters: unread, started, bookmarked, completed, downloaded | Yes | No | W311, "downloaded" in W302 |
| New chapters | A list, and updates | No | W303 |
| Downloads, reading offline | Yes | No | W301, W302 |
| Download ahead while reading, remove after reading | Yes | No | W301, off unless chosen |
| Categories | Yes | No | W304 (0.3) |
| Backups | Yes | No | W305 (0.3) |
| Mark several chapters | Yes | One, or all before it | W311 |
| Leave out groups | Yes | No | 0.3 |
| Warn when a manga is already there from another source | Yes | No | W311 |
| Move to another source | Yes | No | W402 |
| Notes, own cover, statistics | Yes | No | Later, when someone asks |
| Local files | Yes | No | W306 |
| Tracking | 12 services | No | W401 |

## Sources and the rest

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Stores, install, update, trust, settings of a source, filters, search in all | Yes | Yes | - |
| Pin sources, last used first | Yes | No | W311 |
| Hide what is in the library already | Yes | A mark says so | W311 if it is little work |
| Log in and pass checks in a browser | Yes | No | Left out (PLAN.md) |
| DNS over HTTPS, own user agent | Yes | No | When someone asks |
| App lock, widgets, notifications, updates in the background | Yes | - | Never: not on a Switch, or the console does it |
| Languages | Dozens | English | W403 |

"Never" and "when someone asks" are proposals. The owner may change any row.
