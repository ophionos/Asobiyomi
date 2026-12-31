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
- In incognito mode nothing is sent, also not later.
- What couldn't be sent waits in the library (`state_pending`), and is tried again after a few minutes, after a minute if the service has
  a problem or was asked too often, and when the app starts. What a service refuses for good is dropped, with a line in the log.

## Accounts

`accounts.json` in the app's folder has the tokens. They are in no log, not in `library.db`, and in no backup. When a service no longer
accepts one, the account is marked as ended, and what was read waits for the next login.

The number that a service gave this app is in the code. It is public, and says only which app asks.

| | AniList | MyAnimeList |
|---|---|---|
| Asked at | `https://graphql.anilist.co`, documentation: https://docs.anilist.co | `https://api.myanimelist.net/v2`, documentation: https://myanimelist.net/apiconfig/references/api/v2 |
| Login | the site shows a token after the login; it lasts a year and can't be renewed | the browser is sent to `http://localhost/oauth?code=…`, where nobody answers: its address has a code, which the app turns into a token. It is renewed after half of its time, or when it is refused. Not used for a month, it has ended |
| Limit | 90 requests in a minute, at times 30 | not said |
| Score | of 100 | of 10, so 85 comes back as 90 |

The tests use an invented AniList and MyAnimeList (`crates/asobi-testsites/src/tracking.rs`), also in the desktop app with test sites.
