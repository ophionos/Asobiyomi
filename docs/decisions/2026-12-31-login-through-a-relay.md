# A login in a browser goes through a relay in the app

(2026-12-31, #29) The console's browser gives no cookies to the app, and extensions need them. So the browser opens a page that the app
serves on `127.0.0.1`, and the app fetches the real site behind it (`crates/asobi-core/src/login.rs`). The cookies arrive in the jar that
the extensions use. The relay lets in only who has a random key, runs only while the login is open, and listens only inside the device.

- The browser gets the cookies that a page's scripts may read, and not those that are only for the site (`HttpOnly`).
- Each page gets a "Done" button: the app can't know when a login has worked.
- What counts is what the relay saw. The browser's own result can be an error although all went well.
- Off until it has worked on a console: a switch in Settings > Developer turns it on
  ([2027-01-01-pages-on-the-web.md](2027-01-01-pages-on-the-web.md)).
- The owner chose both ways, with a phone as the second. That one comes later: a password must not cross the Wi-Fi readable.
- It can't pass checks like Cloudflare's, or "log in with" another site.
