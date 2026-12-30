# W205 The network client

Status: done · Size: M · Needs: W201 · Who: AI

## Goal

One HTTP client for extensions, stores and images.

## Do

- `crates/asobi-net`: keep connections open, limit how many at once, retry a lost connection once for reads.
- Cookies per site, kept between starts.
- After sleep: drop old connections and go on.
- HTTPS that works in the emulator too, so that live sites can be tried there. It has no certificates without a
  firmware, so bring our own list and compare it with the console's curl.
- Clear errors: no network, site not found, certificate, timeout, HTTP status.

## Not here

- Getting past Cloudflare checks. The app only says that the site asks for a browser.

## Done when

- [x] Tests against a local server for redirects, compression, timeouts, large answers and cookies.
- [x] In the emulator: the extensions work over real HTTPS, and a false certificate is refused.

## Good to know

- `switch/nx.c` opens a new connection for every request. That is slow.
- A wrong clock on the console breaks HTTPS. Say so in the error.

## Result

Done on 2026-12-30, except for the live sites: `crates/asobi-net`, on our own build of curl (D22).

- **HTTPS works in the emulator.** `EMULATOR_RUN=network` runs the four extensions through real HTTPS to a server on the same
  machine. Three reach a page image. The fourth site shows a false certificate, and is refused, as it should be.
- Connections stay open and are used again, but not after 60 idle seconds by the clock, which also covers sleep.
- Cookies are kept in `cookies.json`; only those meant to last.
- `network.json` can name a proxy and more certificates (TESTING.md).

**Not done: the live sites.** Claude's cloud machine may not reach them. `EMULATOR_RUN=live` does it, on any PC with Linux, or on
GitHub with `[live]` in a commit message. That condition moved to W209, which needs live sites anyway.
