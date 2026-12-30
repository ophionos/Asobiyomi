# W204 Source workers

Status: todo · Size: M · Needs: W201 · Who: AI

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

- [ ] Test: one site that never answers doesn't delay another.
- [ ] Test: cancelling returns within 100 ms.
- [ ] The endurance test passes with a 256 MB image cache in memory at the same time.

## Good to know

- Today's guard compares the whole app's memory with a limit. With an image cache it would clean up after every single
  step.
- dexvm's host callback is one function for the process; the engine already keeps the host per thread.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
