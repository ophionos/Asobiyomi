# Local files

The reader's own manga, copied to the card. `crates/asobi-core/src/local.rs` finds and reads them; the library, the requests and the screen
are issue #16.

```
local/
    A manga/                 the folder's name is its address, and its title unless a file says another
        cover.jpg            if there is none: the first page of the first chapter
        ComicInfo.xml        title, author, genres and so on, if there
        Chapter 1.cbz        a zip of pictures
        Chapter 2/           or a folder of them
```

This is Mihon's order (`LocalSource.kt` in 0.21.3), and so are the addresses (`A manga/Chapter 1.cbz`) and the source's number, 0. The same
folder works in both, and a backup fits.

## Rules

- Names are sorted as people do: 2 before 10, and large letters like small ones. Hidden files, and those that Macs add to a zip, don't count.
- In a zip, pictures in folders count too. In a chapter's folder, only those directly in it. As in Mihon.
- A file is what its content says: a `.cbr` that is really a zip opens. Real RAR, 7z and tar archives, `.epub` and damaged files are named
  as unreadable, not left out without a word.
- About the manga: `ComicInfo.xml` in its folder, else Mihon's old `.json`, else what the first chapter with a `ComicInfo.xml` says.
  About a chapter: its own `ComicInfo.xml` gives title, number, group and date. Else its name, and the date of the file.
- An address may come from someone else's backup. One that leads out of the folder is "not found".
- A page may have 64 MB. More is an error, whatever the zip says about its size.

## Unlike Mihon

- We never write into the reader's folder. Mihon copies covers and `ComicInfo.xml` there.
- Chapters are in the order of their files. Mihon sorts by the titles in `ComicInfo.xml`, which mixes them up when they have no numbers.

## Codes

`not_found`, `storage`, `unreadable_file`.
