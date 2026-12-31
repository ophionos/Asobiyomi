# W302 Reading without a network

Status: todo · Size: M · Needs: W301 · Who: AI, the owner tries it on the console

## Goal

In flight mode, the library and every downloaded chapter work as they do online.

## Do

- The reader takes a downloaded chapter from its file, also online, and without opening the extension.
- It works when the extension was removed.
- Next and previous chapter lead to downloaded ones when there is no network, and say when the next one isn't there.
- "Downloaded" as a filter in the library and in a manga's chapters.
- Without a network, screens say so at once and don't wait for a site.

## Not here

- Downloading: W301.

## Done when

- [ ] A screen script with `# offline` opens the library, reads a downloaded chapter to its end, goes on to the next, and keeps the progress.
- [ ] The same with the extension removed.

## Good to know

- `05-offline.txt` already shows library and history without a network.
- The list of a chapter's pages comes from the extension today (`pages` in `reading.rs`). For a downloaded one it must come from the file.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
