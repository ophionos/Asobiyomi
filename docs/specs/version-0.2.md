# Version 0.2: what the owner decides

Planned on 2026-12-31, on top of 0.1. Items and order: [ROADMAP.md](../ROADMAP.md). An answer goes here, with its date. If there is none
yet, we build what is recommended.

| # | Question | Recommended | Changes | Answer |
|---|---|---|---|---|
| 1 | What belongs to 0.2? | Faster big lists, downloads, reading without a network, library updates, refinements. Categories and Mihon backups come in 0.3 | Everything | |
| 2 | Which refinements did you put off? | - (only the owner knows) | W300 | |
| 3 | Which list and which manga were slow, and for about how many seconds? | - (only the owner knows) | W308 | |
| 4 | What happens when the space for downloads is full? | Stop and say so. Never delete by itself. 5 GB unless changed | W301 | |
| 5 | Are downloaded chapters removed once they are read? | No. A button removes those that are read | W301 | |
| 6 | May the console stay awake while it downloads? | Yes, until the queue is empty. The power button still works | W301 | |
| 7 | When does the library update? | Only when the user asks. At the start as an option, off | W303 | |
| 8 | Which manga does an update leave out? | Only finished series | W303 | |

## Why backups are not in it

A backup holds categories, so W304 comes before W305. Both together are a version of their own. If moving over from Mihon matters more than
downloads, swap them: neither needs the other.

## Risks

- **The database changes for the first time** since people use it. A copy is made first and tests start from 0.1's version, but no update of
  a real library has been tried.
- **An extension does one thing at a time.** Downloads, updates and reading from the same source wait for each other. Reading must go
  first.
- **Sleep.** Nothing here can test it. Only the console shows whether a download goes on after waking (W309).
- **Code that 0.1 still changes.** Repairs from W218 come into this branch by merging 0.1 into it, never the other way round.
