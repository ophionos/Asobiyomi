# W226 How much space the pictures may take

Status: done · Size: S · Needs: - · Who: AI, asked for by the owner

## Goal

The user decides how much of the SD card the covers and pages may take that the app keeps.

## Do

- A setting under Storage: 500 MB, 1 GB (as before), 2 GB or 5 GB
- Less space than before takes effect at once: the oldest go

## Not here

- Downloading chapters to keep: W301. They would not count here, and never be deleted by themselves.

## Done when

- [x] A test lowers the limit and sees the oldest go
- [x] The setting shows and changes in the picture tests

## Good to know

- Until now 300 MB of covers and 700 MB of pages, fixed (`limits.rs`). Covers still get at most 300 MB, the rest is for pages.
- 5 GB is about 10,000 pages. The app counts them once after each start, on one thread, and pictures no longer wait for that.

## Result

Done as described.

Not tested: how long counting 5 GB takes on a real SD card.
