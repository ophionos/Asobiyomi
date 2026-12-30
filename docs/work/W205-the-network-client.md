# W205 The network client

Status: todo · Size: M · Needs: W201 · Who: AI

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

- [ ] Tests against a local server for redirects, compression, timeouts, large answers and cookies.
- [ ] In the emulator: the four test extensions reach a page image on their live sites. Started by hand, not on every
      push.

## Good to know

- `switch/nx.c` opens a new connection for every request. That is slow.
- A wrong clock on the console breaks HTTPS. Say so in the error.

## Result

(Fill in at the end: what was done, how it was tested, what was not.)
