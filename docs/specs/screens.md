# Screens

Made for a 1280 x 720 screen held sideways, and for the TV. Everything works with a controller, and by touch in handheld mode.
B always goes back, + asks whether to close the app, - opens the screen's menu, with Downloads as its first entry and few others: a manga's page has the most, nine. The bottom bar shows what the buttons do.

Where several things are chosen from a list, X applies them and B leaves everything as it was. Selecting manga and selecting chapters have the same
buttons: X all, − turned around, Y what to do, B ends it.

| Screen | Shows | Main actions |
|---|---|---|
| Library | Covers in a grid, unread count | A open, X search, Y sort, − downloads, update, filter, view and marks on covers, a random one, several at once, L and R from one category to the next |
| Updates | New chapters, grouped by day | A read, X look for more, Y the manga, − filter, what failed, when the next ones are expected |
| History | Last read first, grouped by day | A continue, X search, Y the manga, − statistics, remove a chapter or a manga |
| Browse | Installed sources, by language, and local files | A open, X search all, Y pin, − hide a source, languages |
| Source | Popular, Latest, Search with filters | A open, X search, Y filter, L and R switch list, − add to the library |
| Search in all sources | A few results of each source | A open, − add to the library, only pinned sources, only those with results |
| Manga | Cover, details, chapters | A read, X library, Y one or several chapters, L or R turn their order, A on the author or the genres searches the source, − download, sort and filter, hide groups, categories, move to another source, notes, tracking |
| Cover | All of it, as large as fits | X save, Y another picture or the source's. A on the cover of a manga opens it |
| Downloads | What waits, and what is on the card | A what to do with it, X stop and go on, − sort, all of them |
| Reader | One page, two pages, or a long strip | L and R turn, ZL and ZR zoom, Y rotate. A opens the menu: L and R another chapter, left and right the page slider, X bookmark. − has what to do with the page (save it, use it as the cover), and the settings, for this manga and for all, each with its value |
| Extensions | Installed, updates, available | A install or update, X search, Y remove |
| Stores | The extension stores, by name | A remove, X add |
| Matches | For each manga that moves, what was found | A tick, X move those with a tick, Y search by hand, − open the old or the new one |
| Expected chapters | A guess for each day, under **Updates > −** | A the manga |
| New version | What is new in the newest release | A update, then restart |
| Benchmarks and tests | Times and results, in Settings > Developer (docs/TESTING.md) | A measure everything |
| Categories | Their names, in the user's order, and how many manga each has | A rename, move or delete, X add |
| Source settings | What the extension offers | as the extension defines |
| Login with a password | Username, password, log in: MangaUpdates only | A types or logs in |
| Tracking | A manga at each service: status, chapters, score, dates, private | A change it, link or unlink it |
| Backups | Those on the card, newest first; then what is in one, and which extensions are missing | A open, then restore, X make one, A on a missing extension goes to Extensions |
| Settings | Sections: appearance, reader, library, downloads, sources, tracking, backups, privacy and storage, network, developer, about | A opens the page of one, and there changes a setting |

The library's manga of one source are under **Browse > −**, to move them to another source: one after the other, all, or several. For many, a screen shows the
match found for each: A ticks it, X moves those with a tick, Y searches by hand, − opens the old or the new one. The library's selection leads there too.

X searches on every tab that can search, and never removes anything.

The tabs "Updates" and "Extensions" carry a number: chapters found since the list was last looked at that aren't read, and extensions with an
update. Looking at the list means 1.5 seconds: walking past it with the controller opens it too. No site or store is asked for the numbers;
they come from what the last check found.

The library and the lists of a source show manga as a compact grid, a comfortable grid or a list (− > View, D49), the library also as covers only. Its grids have 3 to 8 columns, or as many as fit:
with fewer a cover is higher than the screen, with more no word of a title fits below one.
A filter of the library is open, wanted or unwanted, and a line above the covers says what is on. The marks for downloads and language are off at first.
With "Show only what is downloaded" (Settings > Downloads) the library, the lists of chapters and the reader leave out the rest. A line over all tabs says so, and
where nothing is left, a button switches it off.
In the library, the list also names the chapter that was read last. Titles are sorted with their numbers by value: 2 comes before 10.

All categories are sorted the same way until a setting gives each its own order ([why so](../decisions/2027-01-01-an-order-for-each-category.md)).

Categories are a row above the library, which isn't there until the first one is made. "Default" has the manga in none, and is there only
while there are any. The category that was open last is open again after a restart. A search and the filters work on all of them, and then
each says how many it has of what was found. Where the categories of a new manga are
chosen, B means that it isn't added.

Where a source left chapters out, the manga's list has a line that says how many, and so has the reader between two chapters. The
list has none when it is sorted by date, or with the setting that hides them.

Reading mode and page size are "as in the settings" until the user chooses for a manga (`reader_flags`, D26; 0x100: its pages were tall, so
it opens as a strip; 0x200: a strip with gaps). The order and filter of a manga's chapters can be used for all: new manga start with them.

Every screen has four states, and each needs a design: loading, empty (with what to do next), error (with Retry), and filled.

First start: explain in one screen that the app has no sources, and lead to the stores. Don't name a store.

Touch targets are at least 72 pixels. Text is at least 18 pixels. Nothing depends on colour alone.
