# Few long calls to the card, not many short ones

(2027-01-01) The first benchmark on a console: a read or write takes the card about a millisecond however short it is, and a new file about 50.
SQLite asks for one page of 4 KB at a time, so marking 500 manga as read took 6 seconds, nearly all of it waiting.

- `crates/asobi-db/src/vfs.rs` joins writes that follow each other (up to 256 KB) and reads 64 KB ahead where SQLite reads in a row. Before each
  sync everything is handed over, so what counts as saved is as safe as before; the simulated power cuts now also lose parts of long writes.
- Unpacked pages of a RAR or 7z go into one file for each open chapter, no longer one for each page.

Not done: a larger page size for the database. It would have to rewrite everybody's library.
