# Architecture

## The parts

```
 app/ (C++, borealis)          screens, reader, controller and touch
        |
        |  a C interface: requests go in, events come out
        v
 asobi-core (Rust)             library, sources, downloads, stores, settings
   |        |         |
   |        |         +--> asobi-net      HTTP: curl on the Switch, the same on a PC
   |        +------------> asobi-db       SQLite and its migrations
   +---------------------> asobi-engine   the only user of dexvm (D3)
```

Today `app/`, `asobi-core`, `asobi-engine` and `asobi-testsites` exist, with one screen and the hidden diagnostics. The rest is
planned: see [ROADMAP.md](ROADMAP.md).

`app/` holds the program's `main` and links the core as a static library: `libasobi_core.a` on a PC, and `libasobi_switch.a` from
`switch/core` on the Switch. That one adds what only the console has: its network, memory numbers and random numbers. The C files
in `switch/` set up threads and system services.

## Rules

1. Arrows point one way. The core knows nothing about screens; the engine knows nothing about the library.
2. Everything except `app/` and the Switch side of `asobi-net` builds and is tested on a PC.
3. The interface thread never waits for the network, the SD card or an extension. It asks the core and gets an event.
4. Every request can be cancelled. Leaving a screen cancels its work.
5. Limits (memory, threads, downloads at once) live in one table, not in the code that uses them.
6. The app writes only inside `sdmc:/switch/asobiyomi/`, and replaces a file only when the new one is complete.

## Threads

| Thread | Does |
|---|---|
| Interface | borealis, drawing, texture upload |
| Core | Takes requests, owns the database, sends events |
| Source workers (2 or 3) | Run extensions |
| Image workers (2) | Decode and scale pages |

**Why source workers:** dexvm keeps its state per thread, and an extension waits while its request is on the network. So each
opened extension belongs to one worker for its whole life, and one slow site holds up only that worker. An application may use
three of the console's cores.

## Memory

Over a game an app has about 3.2 GB; from the Album about 260 MB. First budgets, to be measured in W216:

| Use | Budget |
|---|---|
| Decoded pages | 256 MB |
| Covers | 32 MB |
| Each opened extension | cleans up above 48 MB |
| Opened extensions kept at once | 4, the least used is closed |

## Between C++ and Rust

- Rust exports plain C functions; strings and answers cross as UTF-8 JSON. Image bytes cross as pointer and length, never as
  JSON or base64.
- `asobi_request(json) -> id`, `asobi_cancel(id)`, and `asobi_next_event()`, which the interface calls once a frame.
- `crates/asobi-core/src/lib.rs` lists the requests and their events. A request can send several events; the last one is never a
  `line`. In C++, a screen owns a `core::Requests`: when the screen goes, its requests are cancelled.
- A panic in Rust ends the app. So the core returns errors, and only a bug panics.

## What comes from elsewhere

The reader, image loading and page-turn maths are adapted from suwayomi-nx (Apache-2.0). Its `ReaderView`, `StripCanvas`,
`ReaderMath` and `StripMath` don't know about its server. `ReaderModel`, `StripModel` and `ProgressSaver` do: their calls to
the server become calls to our core.
