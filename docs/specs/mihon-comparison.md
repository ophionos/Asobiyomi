# Compared with Mihon

What Mihon 0.21.3 can do, and what we have. A number is the issue on GitHub where it was built. Read from both programs' code on 2026-12-31 and 2027-01-01, not from
using them side by side. Mihon is under Apache-2.0: we may take over ideas and code, code with a line in CREDITS.md.

**How we choose.** What people do every day comes first. We take Mihon's way where it fits, and our own where an Android phone and a
console differ: a controller, a large screen, one program at a time, and an SD card.

## What is still missing

- Languages other than English (#20).
- Pages that need a browser open on a phone, or in Chromium NX, a program of its own (#156). Taking a login over from there has yet to be shown on a
  console. Strict checks, such as Cloudflare's, can't be passed for the app.
- Tracking at the other nine services. Most need a secret key, which a public app can't keep.
- In the library's search: comparing numbers, "or", and brackets.
- What a Switch doesn't allow, or doesn't need: work while the app is closed, notifications, widgets, sharing, app lock, volume keys.

## Speed

| What | Mihon | We |
|---|---|---|
| Pages fetched at once | 3, then up to 5, the page on screen first | The same as Mihon (#6) |
| How far ahead | The whole chapter, then the next one | 15 pages, then 2 of the next chapter (#6) |
| A chapter's list of pages | Kept on disk when the chapter closes | On the card, with the pages (#6) |
| Answers of sites | 5 MB on disk | The finished lists are on the card (#7, D42) |
| A manga that was open before | Shows what is stored; asks the site only when told, or if something is missing | As Mihon, and also after a day (#7) |
| Library updates | 5 sources at once, the one with the most manga first, one manga at a time in each | 3 at once, one manga at a time in each (#10, D44) |
| Updates without being asked | Every 12 hours to every week, also in the background | Yes, while the app is open (#102) |
| Skip manga in an update | Completed, with unread chapters, not started, not expected yet: all on at first | Yes, the last three off unless chosen (#103) |
| Search in all sources | 5 at once | 4 at once |
| Downloads | 5 sources and 5 pages at once | One chapter at a time, 5 pages at once (#8, D48) |
| Library's counts | Counted at each look | Kept up to date by the database. Ours should be faster |
| HTTP/2 | Yes | Left out: a trial showed no clear gain (D47) |

With an invented site that takes half a second for a picture, 20 pages took 10.1 seconds in 0.1, and take 2.5 now (on a PC). An invented list
of 18,000 manga takes 2.1 seconds the first time and 0.04 the second.

## Reading

| What | Mihon | We |
|---|---|---|
| Pages, long strip, direction, page size, zoom, background, split double pages | Yes | Yes |
| Bookmarks | Yes | Yes (#11) |
| Skip chapters that are read, hidden, or there twice | Three settings | There twice: always (D32). Two settings for the others (#11) |
| Reading one version marks the others as read | A setting | A setting (#11) |
| Cut off empty borders | Yes | Yes for pages (#11, D45) and for strips (#107): in a webtoon the same for the whole chapter, so that the picture doesn't break between two pages |
| A strip with gaps between the pages | A reading mode | Yes (#107) |
| Darker than the console allows, colour filter, grey | Yes | Darker (#11); four tints with a strength, grayscale and inverted (#108). Not four sliders: tedious with a controller |
| Two pages side by side | Not in 0.21.3; in its unreleased code | Yes: a wide screen is where it helps most (#11, D46) |
| Turning pages by touch zones | Five layouts | Yes (#108): the same, and swapped |
| Save or share a page | Yes | Save (#109). A Switch has nothing to share it with |
| Next chapter, bookmark and a page slider in the reader's menu | Yes | Yes (#44) |
| Say when chapters are missing | Between chapters, and in the manga's list | Yes (#45). Ours doesn't count chapters as missing that the user's own filter hides |
| Back to the general reading settings | For one manga, and for all | Yes (#52) |
| Go to the next chapter without a page between | A setting | A setting (#54) |
| Where a zoomed page starts, wide pages turned or zoomed | Yes | Yes (#55): turned only when the console is held upright |
| Animated pages | Yes | Yes |
| Volume keys, notch, flash for e-paper screens | Yes | Never: not on a Switch |

## Library and manga

| What | Mihon | We |
|---|---|---|
| Sort, search | Yes | Yes |
| Search the library by source or description, exclude words, look in one field only | Yes, also comparing numbers, "or" and brackets | Yes (#104), without those three: hard to type on a console, and the filters do most of it |
| Compact grid, comfortable grid, list | In the library and in sources | Yes (#33, D49) |
| Covers without titles, number of columns | In the library | Yes (#110). One number: our library is never upright |
| Filters: unread, started, bookmarked, completed, downloaded | Yes | Yes (#11, #9) |
| New chapters | A list, and updates | Yes (#10) |
| Downloads, reading offline | Yes | Yes (#8, #9) |
| Download ahead while reading, remove after reading | Yes | Yes, off unless chosen (#8). Keeps the last few, and some categories (#114) |
| Show only what is downloaded, in the whole app | A switch | Yes (#114) |
| Categories | Yes | Yes (#14), each with its own order if wanted (#110) |
| Backups | Yes | Yes, both ways, without Mihon's app settings (#15) |
| Automatic backups | Every 12 hours, keeps 4 | The same, while the app is open (#31) |
| Mark several chapters | Yes | Yes (#11) |
| Leave out groups | Yes | Yes (#100). Also in the list of new chapters, where Mihon has a switch that is off at first |
| Warn when a manga is already there from another source | Yes | Yes (#11) |
| Move to another source | One, or many at once | Yes (#19, #105), also when the extension is gone. Only a match with the same title is taken without asking |
| Notes, own cover | Yes | Yes (#109) |
| Statistics | Yes | Yes (#111), from the history |
| Local files | Yes, also RAR, 7z and EPUB | Yes for zip files and folders (#16), and RAR, 7z, tar and EPUB (#115) |
| Several manga at once: read, download, remove | Yes | Yes (#47), and their categories (#14) |
| Sort by latest chapter, chapters in total or random; filters that exclude | Yes | Yes (#48), and by the last check (#110): when we asked, where Mihon goes by when something changed |
| Downloads and language on the cover, open a random manga | Yes | Yes (#48) |
| Download what an update finds | Yes, also for some categories only | Yes, off unless chosen (#46), also by category (#73) |
| Delete the downloads of a manga that is removed, or of chapters marked as read | Asks; a setting | Yes (#46) |
| Finds downloads on the card again after a new start or a restore | By the names of folders | Yes (#101), by the address in each file |
| Order of the download queue | By date or number, or by hand | Yes (#56) |
| Chapter filters together, and defaults for all manga | Yes | Yes (#52) |
| Search the history, remove one entry | Yes | Yes (#49) |
| Filter the updates, counts on the tabs | Yes | Yes (#49) |
| When the next chapter is expected, and a calendar of them | Yes | Yes (#57), as a list by day. Ours says nothing for a manga that stopped |
| Tracking | 12 services | Yes (#18, #113): AniList, MyAnimeList, MangaUpdates. Most others need a secret key, which a public app can't keep |
| Filter and sort the library by tracking, edit dates, private entries | Yes | Yes (#112). MyAnimeList's dates can be changed, not removed, as in Mihon |

## Sources and the rest

| What | Mihon | We |
|---|---|---|
| Stores, install, update, trust, settings of a source, filters, search in all | Yes | Yes |
| Pin sources, last used first | Yes | Yes (#11) |
| Hide what is in the library already | Yes | Yes (#11), as a setting |
| Add to the library from a source's list | A long press | Under − (#50) |
| Hide single sources | Yes | Yes (#50) |
| Search in all sources: pinned ones, or only those with results | Yes | Yes (#50) |
| Search by a genre or author from a manga's page | Yes | Yes (#50) |
| Incognito mode | For the app, or for single extensions | Yes for the app (#51), and for single extensions (#116) |
| Light or dark, black, colours, how dates look | Settings | Yes, without other colours (#58, D50) |
| Delete the cookies of an extension | Yes | Yes (#59) |
| Log in and pass checks in a browser | Yes | Pages open on a phone or in Chromium NX, which the user installs. A login there is taken over, but not tried on a console (#156). Not strict checks |
| DNS over HTTPS, own user agent | 12 services | Yes (#117), with the three services that are known to take HTTP/1.1 |
| App lock, widgets, notifications, updates in the background | Yes | Never: not on a Switch, or the console does it |
| Languages | Dozens | English (#20) |

"Never" is a proposal. The owner may change any row.
