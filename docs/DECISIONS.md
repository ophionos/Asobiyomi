# Decisions

Newest last. Change one only on purpose, and write down why.

**D1. A new app, not a fork.** (2026-12-30) Mihon's code is tied to Android. suwayomi-nx is good, but every feature assumes
a Suwayomi server. We follow Mihon's behaviour and reuse suwayomi-nx's reader later.

**D2. Extensions run unchanged, through dexvm.** (2026-12-30) Translating them would mean maintaining our own copy of about
1,800 extensions. Embedded Java also works on the Switch, but it is far heavier. dexvm is young, so:

**D3. Only `asobi-engine` may use dexvm.** (2026-12-30) The rest of the app sees a small typed API. If dexvm fails us,
one crate changes.

**D4. dexvm is a pinned copy in `vendor/`.** (2026-12-30) One user reported that its original repository had disappeared.
Updates are deliberate: compare, copy, run the tests, write it in CREDITS.md.

**D5. Clean up by memory used.** (2026-12-30) dexvm counted objects, not bytes. Measured on a PC: 150 rounds with one
scrambled 1114 x 1600 page each held 4.8 GB. With our change the same run peaked at 86 MB. `tests/memory.rs` guards this.

**D6. Rust core, C++ interface.** (2026-12-30) borealis already does controllers, touch and Switch-style menus, and the core
can be tested on a PC. The two meet at a C interface.

**D7. Rust's std through a custom target.** (2026-12-30) The official Switch target has no std, which dexvm needs.
`switch/env.sh` builds std from source with patched C types, a method taken from wotlk-nx. It needs a nightly compiler, so the
version is pinned.

**D8. Mihon's identifiers are kept exactly.** (2026-12-30) Source ids, and manga and chapter addresses, go into the library
unchanged. Backups depend on them.

**D9. No extension files in this repository.** (2026-12-30) Tests download four at a fixed commit and check them. The site
answers in `asobi-testsites` are invented.
