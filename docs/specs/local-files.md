# Local files

The reader's own manga, copied to the card. `crates/asobi-core/src/local.rs` finds and reads them, and `local_source.rs`
answers the interface's requests for source 0 with them. The folder is `switch/asobiyomi/local`; the app makes it at the start.

```
local/
    A manga/                 the folder's name is its address, and its title unless a file says another
        cover.jpg            if there is none: the first page of the first chapter
        ComicInfo.xml        title, author, genres and so on, if there
        Chapter 1.cbz        a zip of pictures
        Chapter 2/           or a folder of them
        Volume 3.epub        or an EPUB of pictures
```

This is Mihon's order (`LocalSource.kt` in 0.21.3), and so are the addresses (`A manga/Chapter 1.cbz`) and the source's number, 0. The same
folder works in both, and a backup fits.

## Rules

- Names are sorted as people do: 2 before 10, and large letters like small ones. Hidden files, and those that Macs add to a zip, don't count.
- In a zip, pictures in folders count too. In a chapter's folder, only those directly in it. As in Mihon.
- A file is what its content says: a `.cbr` that is really a zip opens. Real RAR, 7z and tar archives, novels, and locked and
  damaged files are named as files that can't be opened, where it is known with the reason, not left out without a word.
- About the manga: `ComicInfo.xml` in its folder, else Mihon's old `.json`, else what the first chapter with a `ComicInfo.xml` says.
  About a chapter: its own `ComicInfo.xml` gives title, number, group and date. Else its name, and the date of the file.
- A zip with `META-INF/container.xml` is an EPUB (`crates/asobi-core/src/epub.rs`). Its pages are the pictures in its documents, in the
  order of its list; if none has a picture, all pictures in the list. A picture that is in one document several times is one page.
- An EPUB without pictures, or with more than 10 KB of text for each, is a novel. Looking at all documents takes too long for a list of chapters, so
  there only one from the middle is looked at, and a novel that this misses says so when it is opened.
- An EPUB whose pages are in its `encryption.xml` is locked by a shop. A zip is locked if its first picture needs a password.
- From an EPUB's own list come author and description, if no `ComicInfo.xml` says them.
- An address may come from someone else's backup. One that leads out of the folder is "not found".
- A page may have 64 MB. More is an error, whatever the zip says about its size.

## In the app

- "Local files" is the last source in Browse, whatever languages are chosen. A search in all sources leaves it out while the folder is empty.
- Each visit to a manga looks at its files again, and so does an update of the library. A renamed chapter with the same number stays read.
- A page is read from its file and not copied to the stored pictures. The files of the last two chapters stay open until the reader closes.
- Nothing is downloaded, and the filters for downloads count these manga as downloaded: they can be read without a network.
- A search finds names of folders, and titles, authors and genres of manga that were opened before.
- If the files are gone, the manga stays in the library with what was read, and says so.

## Unlike Mihon

- We never write into the reader's folder. Mihon copies covers and `ComicInfo.xml` there.
- Chapters are in the order of their files. Mihon sorts by the titles in `ComicInfo.xml`, which mixes them up when they have no numbers.
- A chapter that is an EPUB has the name of its file. Mihon takes the title in it, which is often that of the series. We also read a zip's password
  lock and tell novels apart; Mihon shows such a file as an error or as empty.

## Codes

`not_found` (for the interface `file_gone`), `storage`, `unreadable_file`, `novel_file`, `locked_file`, `no_pages`.
