# Compared with Mihon

What Mihon 0.21.3 can do, what we have, and when the rest comes: a number is an issue on GitHub. Read from both programs' code on 2026-12-31, not from using them side
by side. Mihon is under Apache-2.0: we may take over ideas and code, code with a line in CREDITS.md.

**How we choose.** What people do every day comes first. We take Mihon's way where it fits, and our own where an Android phone and a
console differ: a controller, a large screen, one program at a time, and an SD card.

## Speed

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Pages fetched at once | 3, then up to 5, the page on screen first | 1 for each source | Done: the same as Mihon (#6) |
| How far ahead | The whole chapter, then the next one | 3 pages, then 2 of the next chapter | Done: 15 pages, then 2 of the next chapter (#6) |
| A chapter's list of pages | Kept on disk when the chapter closes | The last 20, until the app closes | Done: on the card, with the pages (#6) |
| Answers of sites | 5 MB on disk | 8 MB in memory, until the extension closes | Done our own way: the finished lists are on the card (#7, D42) |
| A manga that was open before | Shows what is stored; asks the site only when told, or if something is missing | Shows what is stored, but asks the site at each visit | Done: as Mihon, and also after a day (#7) |
| Library updates | 5 sources at once, the one with the most manga first, one manga at a time in each | None | Done: 3 at once, one manga at a time in each (#10, D44) |
| Updates without being asked | Every 12 hours to every week, also in the background | No | Done, while the app is open (#102) |
| Skip manga in an update | Completed, with unread chapters, not started, not expected yet: all on at first | Completed | Done, the last three off unless chosen (#103) |
| Search in all sources | 5 at once | 4 at once | - |
| Downloads | 5 sources and 5 pages at once | None | Done: one chapter at a time, 5 pages at once (#8, D48) |
| Library's counts | Counted at each look | Kept up to date by the database | Ours should be faster |
| HTTP/2 | Yes | No: curl is built without it | Left out: a trial showed no clear gain (D47) |

With an invented site that takes half a second for a picture, 20 pages took 10.1 seconds in 0.1, and take 2.5 now (on a PC). An invented list
of 18,000 manga takes 2.1 seconds the first time and 0.04 the second.

## Reading

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Pages, long strip, direction, page size, zoom, background, split double pages | Yes | Yes | - |
| Bookmarks | Yes | Stored, no button | Done (#11) |
| Skip chapters that are read, hidden, or there twice | Three settings | Twice: always (D32) | Done: settings for the others (#11) |
| Reading one version marks the others as read | A setting | No | Done: a setting (#11) |
| Cut off empty borders | Yes | No | Done for pages (#11, D45) and for strips (#107): in a webtoon the same for the whole chapter, so that the picture doesn't break between two pages |
| A strip with gaps between the pages | A reading mode | No | Done (#107) |
| Darker than the console allows, colour filter, grey | Yes | No | Done: darker (#11); four tints with a strength, grayscale and inverted (#108). Not four sliders: tedious with a controller |
| Two pages side by side | Not in 0.21.3; in its unreleased code | No | Done: a wide screen is where it helps most (#11, D46) |
| Turning pages by touch zones | Five layouts | One | Done (#108): the same, and swapped |
| Save or share a page | Yes | No | Saving: done (#109). A Switch has nothing to share it with |
| Next chapter, bookmark and a page slider in the reader's menu | Yes | No: only a list of page numbers | Done (#44) |
| Say when chapters are missing | Between chapters, and in the manga's list | No | Done (#45). Ours doesn't count chapters as missing that the user's own filter hides |
| Back to the general reading settings | For one manga, and for all | No: a choice for one manga stays | Done (#52) |
| Go to the next chapter without a page between | A setting | No | Done: a setting (#54) |
| Where a zoomed page starts, wide pages turned or zoomed | Yes | No | Done (#55): turned only when the console is held upright |
| Animated pages | Yes | Yes | - |
| Volume keys, notch, flash for e-paper screens | Yes | - | Never: not on a Switch |

## Library and manga

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Sort, search | Yes | Yes | - |
| Search the library by source or description, exclude words, look in one field only | Yes, also comparing numbers, "or" and brackets | No | Done (#104), without those three: hard to type on a console, and the filters do most of it |
| Compact grid, comfortable grid, list | In the library and in sources | The comfortable grid | Done (#33, D49) |
| Covers without titles, number of columns | In the library | No | Done (#110). One number: our library is never upright |
| Filters: unread, started, bookmarked, completed, downloaded | Yes | No | Done (#11, #9) |
| New chapters | A list, and updates | No | Done (#10) |
| Downloads, reading offline | Yes | No | Done (#8, #9) |
| Download ahead while reading, remove after reading | Yes | No | Done, off unless chosen (#8). Keeps the last few, and some categories (#114) |
| Show only what is downloaded, in the whole app | A switch | No | Done (#114) |
| Categories | Yes | No | Done (#14), each with its own order if wanted (#110) |
| Backups | Yes | Yes, both ways, without Mihon's app settings | Done (#15) |
| Automatic backups | Every 12 hours, keeps 4 | The same, while the app is open | Done (#31) |
| Mark several chapters | Yes | One, or all before it | Done (#11) |
| Leave out groups | Yes | No | Done (#100). Also in the list of new chapters, where Mihon has a switch that is off at first |
| Warn when a manga is already there from another source | Yes | No | Done (#11) |
| Move to another source | One, or many at once | No | Done (#19, #105), also when the extension is gone. Only a match with the same title is taken without asking |
| Notes, own cover | Yes | No | Done (#109) |
| Statistics | Yes | No | Done (#111), from the history |
| Local files | Yes, also RAR, 7z and EPUB | No | Done for zip files and folders (#16), and RAR, 7z, tar and EPUB (#115) |
| Several manga at once: read, download, remove | Yes | No | Done (#47), and their categories (#14) |
| Sort by latest chapter, chapters in total or random; filters that exclude | Yes | No | Done (#48), and by the last check (#110): when we asked, where Mihon goes by when something changed |
| Downloads and language on the cover, open a random manga | Yes | No | Done (#48) |
| Download what an update finds | Yes, also for some categories only | No | Done, off unless chosen (#46), also by category (#73) |
| Delete the downloads of a manga that is removed, or of chapters marked as read | Asks; a setting | No: they stay | Done (#46) |
| Finds downloads on the card again after a new start or a restore | By the names of folders | No | Done (#101), by the address in each file |
| Order of the download queue | By date or number, or by hand | One can be moved to the top | Done (#56) |
| Chapter filters together, and defaults for all manga | Yes | One at a time, for each manga | Done (#52) |
| Search the history, remove one entry | Yes | Only all of a manga | Done (#49) |
| Filter the updates, counts on the tabs | Yes | No | Done (#49) |
| When the next chapter is expected, and a calendar of them | Yes | No | Done (#57), as a list by day. Ours says nothing for a manga that stopped |
| Tracking | 12 services | No | Done (#18, #113): AniList, MyAnimeList, MangaUpdates. Most others need a secret key, which a public app can't keep |
| Filter and sort the library by tracking, edit dates, private entries | Yes | No | Done (#112). MyAnimeList's dates can be changed, not removed, as in Mihon |

## Sources and the rest

| What | Mihon | We, in 0.1 | Plan |
|---|---|---|---|
| Stores, install, update, trust, settings of a source, filters, search in all | Yes | Yes | - |
| Pin sources, last used first | Yes | No | Done (#11) |
| Hide what is in the library already | Yes | A mark says so | Done (#11), as a setting |
| Add to the library from a source's list | A long press | No: open it first | Done: under − (#50) |
| Hide single sources | Yes | Only languages | Done (#50) |
| Search in all sources: pinned ones, or only those with results | Yes | All of them | Done (#50) |
| Search by a genre or author from a manga's page | Yes | No | Done (#50) |
| Incognito mode | For the app, or for single extensions | No | Done for the app (#51), and for single extensions (#116) |
| Light or dark, black, colours, how dates look | Settings | Light or dark as the console | Done, without other colours (#58, D50) |
| Delete the cookies of an extension | Yes | No | Done (#59) |
| Log in and pass checks in a browser | Yes | No | A trial: logins and looking at pages, not strict checks (#29) |
| DNS over HTTPS, own user agent | 12 services | No | Done (#117), with the three services that are known to take HTTP/1.1 |
| App lock, widgets, notifications, updates in the background | Yes | - | Never: not on a Switch, or the console does it |
| Languages | Dozens | English | #20 |

"Never" and "when someone asks" are proposals. The owner may change any row.
