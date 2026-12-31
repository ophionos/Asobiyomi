# W204 Source workers

Status: done · Size: M · Needs: W201 · Who: AI

## Goal

Extensions run beside each other without freezing the app or filling the memory.

## Do

- A worker keeps its extensions for their whole life, as in ARCHITECTURE.md.
- Requests can be cancelled, also while waiting for the network.
- Memory is counted per extension, not for the whole app. That changes the guard in `asobi-engine`.
- Close the least used extension when more than four are open.

## Not here

- The network client itself (W205).

## Done when

- [x] Test: one site that never answers doesn't delay another.
- [x] Test: cancelling returns within 100 ms.
- [x] The endurance test passes with a 256 MB image cache in memory at the same time.

## Good to know

- Today's guard compares the whole app's memory with a limit. With an image cache it would clean up after every single
  step.
- dexvm's host callback is one function for the process; the engine already keeps the host per thread.

## Result

Done on 2026-12-30: `crates/asobi-core/src/workers.rs`. Each open extension has a thread of its own, at most four at once (D23).

- A cancelled request ends at once. The thread behind it stops waiting for the network within 50 ms; an extension that is busy
  computing finishes its step first, and its answer is thrown away.
- Memory is counted for each thread. An extension cleans up after 48 MB of new memory, whatever the rest of the app holds.
- The endurance test now holds 256 MB beside it. In the emulator it stayed level (see TESTING.md for how to run it).
- On the Switch, new threads now go to the second and third core. Before, all of them shared the first one with the interface.

Not tested: real cores and real memory. Ryubing accepts the change of core but says nothing about its effect.
