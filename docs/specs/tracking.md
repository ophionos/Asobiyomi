# Tracking

What someone reads here goes into their list at a service such as AniList (#18). `crates/asobi-core/src/tracking` has the requests and
the rules, a file for each service says how to talk to it, and `crates/asobi-db/src/tracking.rs` keeps the links.

- A manga is linked by hand, once for each service. After that, a finished chapter is enough.
- Linking looks how far someone is here: from the first chapter that was read up to one that wasn't. Who looked into chapter 100 isn't there yet.
- Linking compares: what was read further, here or there, counts. A manga that isn't in the list yet is added.
- Only the number of the chapter is sent, rounded down: chapter 10.5 is 10.
- A list never loses chapters by reading. Before something is sent, the service is asked what it has; if that is more, it is taken over.
  Only someone who sets the number by hand can go back.
- The first chapter turns "planned" into "reading", the last one (if the service knows how many there are) into "completed".
- A day is the user's own (`minutes_from_utc`), but stored and sent as the services count: as the same date in UTC. MyAnimeList doesn't say how
  a date is removed, so the app doesn't offer it there.
- The library can be filtered by each service where someone is logged in, and sorted by the mean of the scores. Without one comes last, also turned around.
- In incognito mode nothing is sent, also not later.
- What couldn't be sent waits in the library (`state_pending`), and is tried again after a few minutes, after a minute if the service has
  a problem or was asked too often, and when the app starts. What a service refuses for good is dropped, with a line in the log.

## Accounts

`accounts.json` in the app's folder has the tokens. They are in no log, not in `library.db`, and in no backup. When a service no longer
accepts one, the account is marked as ended, and what was read waits for the next login.

The number that a service gave this app is in the code. It is public, and says only which app asks.

| | AniList | MyAnimeList | MangaUpdates |
|---|---|---|---|
| Asked at | `https://graphql.anilist.co`, documentation: https://docs.anilist.co | `https://api.myanimelist.net/v2`, documentation: https://myanimelist.net/apiconfig/references/api/v2 | `https://api.mangaupdates.com/v1`, where its documentation is too |
| Login | the site shows a token after the login; it lasts a year and can't be renewed | the browser is sent to `http://localhost/oauth?code=…`, where nobody answers: its address has a code, which the app turns into a token. It is renewed after half of its time, or when it is refused. Not used for a month, it has ended | name and password, typed on the console, become a token. How long it lasts isn't said; logging out anywhere ends it. The password isn't kept |
| Limit | 90 requests in a minute, at times 30 | not said | one change in five seconds; more are refused with 412 or 429 |
| Score | of 100 | of 10, so 85 comes back as 90 | of 10 with one decimal |

## MangaUpdates

- The password must not go over the page for a phone: that way isn't encrypted. So `track_door` refuses this service, and the login screen asks for it.
- Each user has five lists (reading, wish, complete, unfinished, on hold), and can make more. The list is the status: wish is "planned", and
  unfinished is "dropped". There is no "reading again". A list that the user made counts as "reading", and a manga stays in it until another
  status is chosen here.
- It names the newest chapter, not how many there will be, so the last chapter doesn't turn "reading" into "completed". It keeps no dates.
- Adding, changing and scoring are separate requests. Only what is different there is sent, so a second try finishes what a refusal cut short.
- Its rules (read on 2027-01-01 in https://api.mangaupdates.com/openapi.yaml): name it where its data is shown, with a link where possible, about
  two searches a second, keep answers, wait after 429 and 503, name the app and how to reach its makers, and don't look like a browser. So the
  login screen names it, the user agent is the app's name with the address of its GitHub page (never the one from the settings), and after each change five seconds pass before the next.
- Compared with the real service on the same day, without an account: search, one manga, an unknown manga, a wrong login and a refused token
  answer as the code expects. Lists and scores were compared only with its description.

The tests use an invented AniList, MyAnimeList and MangaUpdates (`crates/asobi-testsites/src/tracking.rs`), also in the desktop app with test sites.
