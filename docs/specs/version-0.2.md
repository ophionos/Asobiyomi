# Version 0.2: what the owner decides

Planned on 2026-12-31, on top of 0.1. Items and order: [ROADMAP.md](../ROADMAP.md). An answer goes here, with its date. If there is none
yet, we build what is recommended.

| # | Question | Recommended | Changes | Answer |
|---|---|---|---|---|
| 1 | What belongs to 0.2? | Speed, downloads, reading without a network, library updates, small things from Mihon, refinements. Categories and Mihon backups come in 0.3 | Everything | 2026-12-31: also close the gap to Mihon in functions and speed, with its good ideas and our own. Whether categories and backups wait is open |
| 2 | Which refinements did you put off? | - (only the owner knows) | W300 | |
| 3 | Which list and which manga were slow, and for about how many seconds? | - (only the owner knows) | W308 | |
| 4 | What happens when the space for downloads is full? | Stop and say so. Never delete by itself. 5 GB unless changed | W301 | |
| 5 | Are downloaded chapters removed once they are read? | No. A button removes those that are read | W301 | |
| 6 | May the console stay awake while it downloads? | Yes, until the queue is empty. The power button still works | W301 | |
| 7 | When does the library update? | Only when the user asks. At the start as an option, off | W303 | |
| 8 | Which manga does an update leave out? | Only finished series | W303 | |
| 9 | Which small things from Mihon matter most to you, and which don't? | The order in W311 | W311 | |

## Why backups are not in it

A backup holds categories, so W304 comes before W305. Both together are a version of their own. If moving over from Mihon matters more than
downloads, swap them: neither needs the other.

## Risks

- **It is a lot.** If it takes too long, W311 stops after any of its points, and 0.2 is released with what is done.
- **Several pages at a time (W310)** changes how extensions fetch pictures. It works with the four extensions of the tests. Others may
  surprise us: then their pages load one by one, as before.
- **The database changes for the first time** since people use it. A copy is made first and tests start from 0.1's version, but no update of
  a real library has been tried.
- **An extension does one thing at a time.** Downloads, updates and reading from the same source wait for each other. Reading must go
  first.
- **Sleep.** Nothing here can test it. Only the console shows whether a download goes on after waking (W309).
- **Code that 0.1 still changes.** Repairs from W218 come into this branch by merging 0.1 into it, never the other way round.
