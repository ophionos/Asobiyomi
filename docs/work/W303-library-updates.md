# W303 Library updates, and the list of new chapters

Status: todo · Size: L · Needs: - · Who: AI, the owner tries it on the console

## Goal

One button asks all sources for new chapters, and one list shows what is new.

## Do

- "Update library" in the library, and for one manga as today. It can be cancelled, and reading goes on meanwhile.
- Its progress, and at the end how many are new and which manga failed, with the reason.
- A list of new chapters, newest first, grouped by day. A opens one.
- Go through the library source by source, several sources at once, the one with the most manga first, as Mihon does. At most four
  extensions are open, and one stays free for whoever reads.
- Be polite to sites: one request at a time for each extension.
- Leave out what the user's settings say, such as finished series.

## Not here

- Updates while the app is closed (left out in PLAN.md).
- Downloading new chapters by itself. It can follow when both work.

## Done when

- [ ] A PC test updates 200 manga from the four test extensions: new chapters are listed once, and one broken site doesn't stop the others.
- [ ] Reading a page during an update waits at most for the one request that runs in that extension.
- [ ] A screen script updates, looks at the list and opens a chapter, on a PC and in the emulator.

## Good to know

- `state_date_fetch` already says when a chapter was first seen. The first time a manga is opened, all its chapters are new: they must not
  fill the list.
- Mihon can leave out four kinds: finished series, those with unread chapters, those never started, and those not expected to have
  anything new yet.
- Mihon asks 5 sources at once, and in each one manga after the other (`LibraryUpdateWorker.kt`).
- A refresh of one manga exists (`refresh` in `reading.rs`), and so does the merge that keeps progress.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
