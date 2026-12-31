# W311 Small things that Mihon can do

Status: todo · Size: L · Needs: - · Who: AI, the owner chooses

## Goal

Someone who comes from Mihon doesn't miss the small things they use every day.

## Do

In this order. Each is finished and tested on its own, so that the item can stop after any of them.

1. Bookmarks: set, show and filter by them.
2. Filters in the library: unread, started, bookmarked, completed.
3. Mark several chapters at once.
4. Reading one version of a chapter marks the others as read. Skip chapters that are read or hidden. Both as settings.
5. Pinned sources first, then the one used last.
6. A warning when a manga is already in the library from another source.
7. Two pages side by side, for the TV and handheld mode.
8. Cut off empty borders.
9. Darker than the console allows, for reading at night.

## Not here

- What has its own item, see [specs/mihon-comparison.md](../specs/mihon-comparison.md).

## Done when

- [ ] Each point that was done has a screen script or a test, and its row in the comparison says so.
- [ ] Settings keep Mihon's numbers where a backup carries them.

## Good to know

- The library stores bookmarks already, and `reading.rs` knows Mihon's numbers for filtering by them.
- Point 7 touches the reader's largest files. If it grows, it gets its own item.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
