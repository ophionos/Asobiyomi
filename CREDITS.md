# Credits

| What | Where | Licence | Used for |
|---|---|---|---|
| [dexvm](https://github.com/tachibana-shin/dexvm) 0.2.0 by tachibana-shin | `vendor/dexvm` | Apache-2.0 | Running Mihon extensions |
| [dexvm-wasm](https://github.com/Yswag/dexvm-wasm) at `c355b3d` | `vendor/dexvm` (its changes), `vendor/dexvm-bridge` | Apache-2.0 | Many compatibility fixes, and the JSON bridge |
| [wotlk-nx](https://github.com/nx-mod/wotlk-nx) at `fa0e20b` | `switch/aarch64-nintendo-switch-newlib.json`, `switch/libc-0.2.186-switch.patch`, `switch/env.sh`, the thread-pointer part of `switch/app/src/nx.c` | MIT or Apache-2.0 | Rust's standard library on the Switch |
| [libc](https://github.com/rust-lang/libc) 0.2.186 | downloaded by `switch/env.sh` | MIT or Apache-2.0 | C types |
| [libnx](https://github.com/switchbrew/libnx) and [devkitPro](https://devkitpro.org) | build tools and libraries | ISC and others | Building and running on the Switch |

The behaviour to match is [Mihon](https://github.com/mihonapp/mihon)'s (Apache-2.0). No Mihon code is included yet.

## Our changes to the vendored code

- `vendor/dexvm-memory-fix.patch`: dexvm also cleans up when the host asks for it, and after 100,000 objects instead of
  1,000,000.
- `vendor/bridge-native-and-gc.patch`: the bridge runs natively with a host callback, and asks for a clean-up by memory
  used.
- `vendor/dexvm/src/vm/mod.rs`: on the Switch (`target_os = "horizon"`) extensions get the in-memory files that
  dexvm-wasm made for WebAssembly, so they never touch the SD card.
- `vendor/dexvm-bridge/Cargo.toml`: paths, and no release profile.
