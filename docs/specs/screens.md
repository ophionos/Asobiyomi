# Screens for 0.1

Made for a 1280 x 720 screen held sideways, and for the TV. Everything works with a controller, and by touch in handheld mode.
B always goes back, + quits, - opens the screen's menu. The bottom bar shows what the buttons do.

| Screen | Shows | Main actions |
|---|---|---|
| Library | Covers in a grid, unread count | A open, Y sort, X refresh |
| History | Last read first, grouped by day | A continue, X remove |
| Browse | Installed sources, by language | A open, X search all |
| Source | Popular, Latest, Search with filters | A open, L and R switch list |
| Manga | Cover, details, chapters | A read, X add to library, Y mark read |
| Reader | One page, two pages, or a long strip | L and R turn, ZL and ZR zoom, Y rotate |
| Extensions | Installed, updates, available | A install or update, X remove |
| Source settings | What the extension offers | as the extension defines |
| Settings | Stores, reader, storage, about | A change |

Every screen has four states, and each needs a design: loading, empty (with what to do next), error (with Retry), and filled.

First start: explain in one screen that the app has no sources, and lead to **Settings > Stores > Add**. Don't name a store.

Touch targets are at least 72 pixels. Text is at least 18 pixels. Nothing depends on colour alone.
