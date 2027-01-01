# libarchive 3.8.9, in parts

From https://github.com/libarchive/libarchive at the tag `v3.8.9`: the files that reading RAR, 7z and tar needs, unchanged, and its licences (`COPYING`).
`crates/asobi-archive` compiles them with its own `config.h`. A new version: copy the files with the same names, then run that crate's tests.
