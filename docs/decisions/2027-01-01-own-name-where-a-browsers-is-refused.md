# The app's own name where a site refuses a browser's

(2027-01-01, #29) The app introduces itself as a phone's browser, which most sites want. Some refuse a program that says so but doesn't behave
like a browser, and take it under a name of its own. The owner saw that on a console: with another user agent the source opened.

- Only after a site has asked for a browser, the request goes out once more as `Asobiyomi/` and the version.
- If that works, the site gets this name until the app closes. All other sites keep the usual one.
- A site that refuses both isn't asked twice again for ten minutes.
- A user agent that the user or an extension chose is never replaced.
