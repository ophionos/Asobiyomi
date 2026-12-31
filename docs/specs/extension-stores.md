# Extension stores and extensions

What Mihon calls a store is a web address that lists extensions. The app ships with none (README). Read from Mihon's code on
2026-12-30.

## Reading a store

The user types an address. Fetch it, unpack it if it starts with the gzip bytes `1f 8b`, then look at the first byte:

| First byte | Format |
|---|---|
| `[` | Old list. Allowed only if the address ends in `/index.min.json`: the store itself is `/repo.json` beside it |
| `{` | Old `repo.json`, or the new format as JSON. If the old one has `indexV2`, start again with that address |
| anything else | The new format as protobuf |

New format, protobuf field numbers:

- **Store:** 1 name, 2 badge label, 3 signing key, 4 contact (1 website, 2 discord), 5 icon, 101 the extensions, 102 or their
  address
- **Extension:** 1 name, 2 package, 3 files (1 APK, 2 icon), 4 library version, 5 version code, 6 version name, 7 content
  warning (1 safe, 2 mixed, 3 adult), 8 sources
- **Source:** 1 id, 2 name, 3 language, 4 home page, 5 mirrors, 7 message

## Installing

1. Refuse a library version other than 1.6, the one Mihon supports now. dexvm runs 1.4 as well, but stores no longer publish it.
2. Download the APK to a temporary file, at most 20 MB.
3. **Check the signature.** The APK's signing certificate must have the SHA-256 that the store names as its signing key. dexvm
   doesn't check this, and an extension is code from the internet. No match: delete the file and say why. The same check runs
   each time it opens.
4. Open it with the engine and compare package and version with the list.
5. Move it to `extensions/<package>.apk`, then write the database.

An update must have the same signing key as the installed version. An extension copied to the SD card by hand is listed as
**not trusted** and stays closed until the user allows it. Only the offline tests in the diagnostics open it before, without the real network.

## What an extension can do

It can reach any web address, and nothing else: its files are in memory, and it has no access to the SD card, other extensions
or the library. It can read cookies, which are kept per site.
