# Checks for new chapters without being asked

(2027-01-01; the owner chose to have both built, the details are ours) D44 had one setting, for a check at each start. Someone who only puts
the console to sleep never starts the app.

- **One choice: never, at each start, or when the last check is so old.** Never stays the first value, and whoever had chosen "at each start" keeps it.
- **The core looks once a minute** whether it is time. That costs nothing, and after the console slept the check should come before it is put away again.
- **What counts as the last check:** one of the whole library that ran to its end, whoever started it. Not one of a category, nor one that
  was stopped, had no network, or got an answer from nobody. After a stop, or when nobody answered, the app waits an hour.
- **It stays quiet** unless it found something: nobody waits for it, and someone may be reading.
- **Three more kinds of manga can be skipped, all off at first.** Mihon has them on. Turned on by an update of the app, they would silently check less than before.
  They count for every check, as in Mihon, but not for Refresh on a manga's page. The message at the end says how many were skipped.
- **"Not expected yet" looks at the first likely day after the last chapter,** not at the next one from today: once that day has passed, the manga is
  asked for each time until a chapter comes. A manga nobody can guess for is always asked for.
