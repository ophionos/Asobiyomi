# We look up names over HTTPS ourselves

(2027-01-01, #117) curl knows DNS over HTTPS. But each of our threads has its own curl, so each would ask for each name, again after every
minute, whatever the service says about how long an answer is valid. It also wants a real certificate, so no test could reach it. So
`crates/asobi-net/src/names.rs` asks the service, keeps the answers for all threads as long as they are valid, and tells curl the address.

- A redirect may lead to another name, so with a service chosen we follow redirects step by step. Without one, curl does, as before.
- A new name costs one small request. All go over one connection, one at a time.
- If the service fails, that is said. Asking the console's DNS instead would be quicker, but then the provider hears what the user wanted to keep from
  it, and a blocked site looks as if it were gone.
- The service's own addresses are in the app, because the provider may block its name too.
- Names at home (`nas.local`, names without a dot) go to the console's DNS.
- Only IPv4, as in our curl on the Switch.
- **Three services: Cloudflare, Google and Control D.** Our curl speaks HTTP/1.1. Quad9 gave that up in December 2025, and Mullvad needs HTTP/2
  (MikroTik's manual lists which services take HTTP/1.1, and so does Quad9's blog). These three leave no sites out.
