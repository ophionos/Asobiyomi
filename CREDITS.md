# Credits

| What | Where | Licence | Used for |
|---|---|---|---|
| [dexvm](https://github.com/tachibana-shin/dexvm) 0.2.0 by tachibana-shin | `vendor/dexvm` | Apache-2.0 | Running Mihon extensions |
| [dexvm-wasm](https://github.com/Yswag/dexvm-wasm) at `c355b3d` | `vendor/dexvm` (its changes), `vendor/dexvm-bridge` | Apache-2.0 | Many compatibility fixes, and the JSON bridge |
| [wotlk-nx](https://github.com/nx-mod/wotlk-nx) at `fa0e20b` | `switch/aarch64-nintendo-switch-newlib.json`, `switch/libc-0.2.186-switch.patch`, `switch/env.sh`, the thread-pointer part of `switch/nx.c` | MIT or Apache-2.0 | Rust's standard library on the Switch |
| [borealis](https://github.com/xfangfang/borealis) by natinusala, xfangfang and others, at `8eb473b` | downloaded by `app/CMakeLists.txt`; `switch/startup.c` is adapted from its `switch_wrapper.c`, `app/src/ui/button_bar.cpp` from its `hint.cpp` | Apache-2.0 | The interface. It contains nanovg, yoga, fmt, tweeny, tinyxml2, nlohmann/json, glfw and libpulsar, under MIT, zlib, ISC and similar licences. Its two GPL files are left out (D20) |
| [Material Icons](https://github.com/google/material-design-icons) | from borealis | Apache-2.0 | Icons |
| [Noto Sans](https://github.com/googlei18n/noto-fonts) | `app/resources/font` | OFL-1.1 | Text where the console's font is missing, and letters it lacks. The letters in `buttons.ttf` too: `tools/make-button-font.py` makes it |
| Noto Sans [Thai](https://github.com/notofonts/thai), [Symbols, Symbols 2](https://github.com/notofonts/symbols) and [Math](https://github.com/notofonts/math), and [Noto Emoji](https://github.com/googlefonts/noto-emoji) | `app/resources/font/more.ttf`, which `tools/make-more-letters.py` makes | OFL-1.1 | Signs, emoji and Thai |
| Noto Sans [Arabic, Hebrew, Devanagari, Bengali, Gurmukhi, Gujarati, Oriya, Tamil, Telugu, Kannada, Malayalam and Sinhala](https://github.com/notofonts) | `app/resources/font/scripts`, which `tools/make-script-fonts.py` makes | OFL-1.1 | Scripts whose letters join or move |
| [HarfBuzz](https://github.com/harfbuzz/harfbuzz) 15.2.0 | downloaded by `app/text/text.cmake` | HarfBuzz's own (like MIT) | Which shape a letter has in its word |
| [SheenBidi](https://github.com/Tehreer/SheenBidi) 3.1.0 | downloaded by `app/text/text.cmake` | Apache-2.0 | The order of letters in lines that run from the right |
| [glm](https://github.com/g-truc/glm) 1.0.3 | downloaded by `app/CMakeLists.txt` | MIT | borealis's deko3d part |
| [SQLite](https://sqlite.org), through [rusqlite](https://github.com/rusqlite/rusqlite) 0.44 | downloaded by cargo | public domain, MIT | The library |
| [curl](https://curl.se) 8.24.0 | downloaded by `switch/curl.sh` | curl's own (like MIT) | The network on the Switch |
| [mbedTLS](https://github.com/Mbed-TLS/mbedtls) 3.6.8 | downloaded by `switch/mbedtls.sh` | Apache-2.0 | HTTPS on the Switch |
| Mozilla's certificates, as [webpki-root-certs](https://github.com/rustls/webpki-roots) | downloaded by cargo | CDLA-Permissive-2.0 | Whom HTTPS trusts |
| [rsa](https://github.com/RustCrypto/RSA) 0.10 and [p256](https://github.com/RustCrypto/elliptic-curves) 0.14 | downloaded by cargo | MIT or Apache-2.0 | Checking who signed an extension |
| [libarchive](https://github.com/libarchive/libarchive) 3.8.9 | `vendor/libarchive`, the files that reading RAR, 7z and tar needs, unchanged. Three old RAR files of its tests are in `crates/asobi-archive/tests/files` | BSD-2-Clause | The reader's own files |
| [xz](https://github.com/tukaani-project/xz), through [liblzma-sys](https://github.com/Portable-Network-Archive/liblzma-rs) | downloaded by cargo | 0BSD, MIT or Apache-2.0 | The same, for 7z |
| [suwayomi-nx](https://github.com/RaymarMonte/suwayomi-nx) at `e8e99aa` | `app/suwayomi`: image decoding, page fits, zoom, the strip, the grid and the reader's views and models (`ui/reader`, cut down to one `Backend.hpp`), with tests and test pictures. `app/src/screens/reader.cpp` is adapted from its `ReaderActivity`, `app/src/ui/picture.cpp` from its `CoverImage`. `ui/TextFit` is rewritten. `ui/CoverGrid` gives the kept focus back to the right item and can change the size of its cells, scrolls by rows when a cell is lower than its row, and takes taps between two rows, `image/JpegDecoder.cpp` shows JPEGs that are odd but whole, `image/DecodedImage.cpp` finds empty borders, and the reader's model and view show two pages side by side. `core/RuntimeProfile.hpp`, `core/AppConfig.hpp`, `net/Priority.hpp`, `image/ImageLoader`, `images.cmake` and `tests/test_image_loader.cpp` are ours or cut down | Apache-2.0 | Images and the reader |
| [libwebp](https://chromium.googlesource.com/webm/libwebp) 1.6.0 | downloaded by `app/suwayomi/images.cmake` | BSD-3-Clause | WebP images |
| [libavif](https://github.com/AOMediaCodec/libavif) 1.4.2 | downloaded by `app/suwayomi/images.cmake` | BSD-2-Clause | AVIF images |
| [dav1d](https://code.videolan.org/videolan/dav1d) 1.5.0 | from devkitPro | BSD-2-Clause | The pictures in AVIF files |
| [libjxl](https://github.com/libjxl/libjxl) 0.13.0 | downloaded by `app/suwayomi/images.cmake` | BSD-3-Clause | JPEG XL images |
| [Highway](https://github.com/google/highway) 1.2.0 | downloaded by `app/suwayomi/images.cmake` | Apache-2.0 or BSD-3-Clause | A part of the JPEG XL decoder |
| [libjpeg-turbo](https://libjpeg-turbo.org) and [libpng](http://www.libpng.org) | from devkitPro | IJG, BSD-3-Clause, libpng | JPEG and PNG images |
| [doctest](https://github.com/doctest/doctest) 2.4.12 | downloaded by the tests | MIT | C++ tests |
| [libc](https://github.com/rust-lang/libc) 0.2.186 | downloaded by `switch/env.sh` | MIT or Apache-2.0 | C types |
| [libnx](https://github.com/switchbrew/libnx) and [devkitPro](https://devkitpro.org) | build tools and libraries | ISC and others | Building and running on the Switch |

The behaviour to match is [Mihon](https://github.com/mihonapp/mihon)'s (Apache-2.0). Two parts come from version 0.21.3:
`crates/asobi-core/src/expected.rs` is a port of its `ReleaseSchedule.kt` and `ReleasePattern.kt`, with examples from their tests, and
`crates/asobi-core/src/missing.rs` follows the rules of its `MissingChapters.kt`, and takes two examples from its tests.

## Our changes to the vendored code

- `app/text/nanovg.patch`, applied to borealis's copy of nanovg: it asks `app/text` for texts whose letters join, move or run from the right.
- `vendor/dexvm-memory-fix.patch`: dexvm also cleans up when the host asks for it, and after 100,000 objects instead of
  1,000,000.
- `vendor/bridge-native-and-gc.patch`: the bridge runs natively with a host callback, and asks for a clean-up by memory
  used.
- `vendor/dexvm/src/vm/mod.rs`: on the Switch (`target_os = "horizon"`) extensions get the in-memory files that
  dexvm-wasm made for WebAssembly, so they never touch the SD card.
- `vendor/dexvm-bridge/src/cookies.rs`: one cookie jar for all threads.
- `vendor/dexvm-bridge/src/engine.rs`: cookies from answers that the app fetched itself (`store`).
- `vendor/dexvm-bridge/src/engine.rs`: a clean-up when a thread's memory has grown since its last one, not when the whole app is
  above a limit.
- `vendor/dexvm/src/vm/native/android/graphics.rs`: parts of pictures are drawn row by row, without copying the pictures first.
- `vendor/dexvm/src/vm/native/android/mod.rs` and `class.rs`: `Resources.getConfiguration`, which describes the device.
- `vendor/dexvm/src/vm/native/android/drawing.rs`: rectangles with fields, matrices, cropping, scaling, parts of a picture, and small calls.
- `vendor/dexvm/src/vm/native/java`: `MessageDigest` knows the checksums that Android and Bouncy Castle know, and `Mac` two more.
- `vendor/dexvm/src/vm/native/java/util/arraydeque.rs`: `ArrayDeque` (Java and Kotlin) and `LinkedList` are full lists.
- `vendor/dexvm/src/vm/native/serialization/encoder.rs` and `decoder.rs`: `AbstractEncoder` and the rest of `AbstractDecoder`, for
  extensions with a format of their own.
- `vendor/dexvm/src/vm/native/java/util/regex`: patterns may name a block of Unicode, such as `\p{InCombiningDiacriticalMarks}`.
- `vendor/dexvm/src/vm/native/proto.rs`: protobuf fields that are raw bytes, and null or an empty list for what a message doesn't have.
- `vendor/dexvm/src/vm/native/okio/buffer.rs`: the calls of okio's `Buffer`, `BufferedSink` and `BufferedSource` that were missing.
- `vendor/dexvm/src/vm/native/okio/utf8.rs`: okio's `Utf8`, the number of bytes that a text takes.
- `vendor/dexvm/src/vm/native/serialization.rs`: a sealed class falls back on the default that the module gives for unknown kinds.
- `vendor/dexvm/src/vm`: a clean-up also in the middle of a call (`clean_up_in_call`), and JSON data that is shared instead of copied.
- `vendor/dexvm-bridge/src/engine.rs` (`prepareImage`, `give_answer`) and `vendor/dexvm/src/vm` (`start_preparing`): a page's request can be learned
  without sending it, and answered later. A limit of requests per second doesn't sleep meanwhile, and counts it once.
- `vendor/dexvm/src/vm`: how long an extension paused by itself is counted (`pause`), and the members of a JSON object are matched
  without copying them, nor the names of a class's fields.
- `vendor/dexvm-bridge/src/engine.rs` (`preference_json`): the numbers in an extension's settings keep their kind.
- `vendor/dexvm-bridge/Cargo.toml`: paths, and no release profile.
