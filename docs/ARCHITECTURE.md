# Architecture

## The parts

```
 app/ (C++, borealis)          screens, reader, controller and touch
        |
        |  a C interface: requests go in, events come out
        v
 asobi-core (Rust)             library, sources, downloads, stores, settings
   |        |         |
   |        |         +--> asobi-archive  RAR, 7z and tar files, with libarchive
   |        |         +--> asobi-net      HTTP: curl, on the Switch our own build (D22)
   |        +------------> asobi-db       SQLite and its migrations
   +---------------------> asobi-engine   the only user of dexvm (D3)
```

All of these exist. `asobi-testsites` adds invented answers for tests. What is still to come: the issues on GitHub.

`app/` holds the program's `main` and links the core as a static library: `libasobi_core.a` on a PC, and `libasobi_switch.a` from
`switch/core` on the Switch. That one adds what only the console has: memory numbers, whether it is online, and random numbers. The C files
in `switch/` set up threads and system services.

## Rules

1. Arrows point one way. The core knows nothing about screens; the engine knows nothing about the library.
2. Everything except `app/` and `switch/` builds and is tested on a PC.
3. The interface thread never waits for the network, the SD card or an extension. It asks the core and gets an event.
4. Every request can be cancelled. Leaving a screen cancels its work.
5. Limits (memory, threads, downloads at once) live in one table, `crates/asobi-core/src/limits.rs`, and for decoded images in
   `app/suwayomi/core/RuntimeProfile.hpp`, not in the code that uses them.
6. The app writes only inside `sdmc:/switch/asobiyomi/`, except for its own file when the user updates it (`own_file.rs`), and replaces a file only when the new one is complete.
   A replacement that was cut short is finished at the next start (`finish_replacing`).

## Threads

| Thread | Does |
|---|---|
| Interface | borealis, drawing, texture upload |
| Core | Takes requests, owns the database, sends events |
| One for each open extension, at most 4 | Runs it |
| Pool (4) | Covers, stores, files on the card |
| Local files (1) | Pages of the reader's own files |
| Pages (5, from the Album 2) | Fetch pages for the extensions (D47) |
| Login (5, only while one is open) | Serve a source's site to a browser (`login.rs`; `web.rs` finds the page) |
| Door (1, only while a login for tracking is open) | The page for a phone (`door.rs`) |
| Check (1, for a moment) | Opens an extension that was just downloaded, before it is installed |
| Image workers (2) | Decode and scale pages |

Downloads (`crates/asobi-core/src/downloads.rs`) use the page threads when nobody waits for a page, and an update of the library
(`updates.rs`) three of the extensions' threads (D48, D44). Both survive the screen that started them, not the app: what is left of
the downloads goes on at the next start.

Memory is asked for through `crates/asobi-engine/src/memory.rs` (D30). A thread calls `give_back` before it ends. A thread that has ended must be joined: the Switch frees its stack only then.

**Why a thread for each extension (D23):** dexvm keeps its state per thread, and an extension waits while its request is on the
network. So a slow site holds up only itself. An application may use three of the console's cores: the interface has the first, all
other threads share the second and third.

## Memory

Over a game an app has about 3.2 GB; from the Album about 260 MB. First budgets, to be measured on a console (#13):

| Use | Budget |
|---|---|
| Decoded pages | 256 MB |
| Covers | 32 MB |
| Each opened extension | cleans up after 48 MB more, also in the middle of a request (D37). Half of all memory at most |
| Opened extensions kept at once | 4, the least used is closed |
| Unpacking a RAR or 7z | 256 MB, from the Album a sixth of all. Two can be open |
| Pages between their fetch and their extension | 5, from the Album 2, each as large as its file |

## Between C++ and Rust

- Rust exports plain C functions; strings and answers cross as UTF-8 JSON. Image bytes cross as pointer and length, never as
  JSON or base64.
- `asobi_request(json) -> id`, `asobi_cancel(id)`, and `asobi_next_event()`, which the interface calls once a frame.
- `crates/asobi-core/src/lib.rs` lists the requests and their events. A request can send several events; the last one is never a
  `line`, a `part` or a `progress`. Events with the number 0 come from the core itself: how downloads and an update of the library go on
  (`core::News`). Long lists come in parts of 250, and the interface stops taking answers after 6 ms of a frame. In C++, a screen owns a `core::Requests`: when the screen goes, its requests are cancelled.
- A panic in Rust ends the app. So the core returns errors, and only a bug panics.

## What comes from elsewhere

The reader, image loading and page-turn maths in `app/suwayomi` are adapted from suwayomi-nx (Apache-2.0). They reach the rest of the
app only through `ui/reader/Backend.hpp`, which `app/src/screens/reader.cpp` fills with calls to our core.

## The screens

`app/src/screens` has one file for each screen, `app/src/ui` what they share: `Screen` and `Tab` (frame, buttons, the four states),
`List` (rows or manga, only as many views as fit), `views` (which way manga are shown), `popups` and `picture`. Screens are built in C++, not in XML. Each writes `screen
name: ...` to the log, which the test scripts wait for. An exception on one screen is logged and the app goes on.
A name of a manga, chapter or source goes to the log only through `incognito::named` (`log::named` in the core), which leaves it out in incognito mode.
In the core, words about a source go through `App::named_of`: its extension may be incognito by itself.

At most one picture is handed to the graphics chip in a frame, covers and strip tiles alike: borealis waits for the chip each time.
