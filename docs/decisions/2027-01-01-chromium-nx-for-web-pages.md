# Pages that need a browser open in Chromium NX, if it is installed

(2027-01-01, #156) The console's own browser may be refused, and a page with an embedded video needs a complete browser. The owner chose Chromium
NX where it is installed, and only the code for a phone where it isn't. All of this was read in the source of its version 0.2.0 and of Sphaira.

- The console's browser stays only for a login through the app (`login.rs`), and is no longer offered for other pages. Where it fails, the
  screen points to Chromium NX.
- Chromium NX has to be a title of its own, so Asobiyomi starts it like a game. It knows the number that Sphaira gives such a title. Otherwise
  the user starts it: the page waits in its file `launch.txt`.
- That file is the whole command line, and each version may have another one. So the app reads the line in the installed program and changes only
  its last word, the page. If there is no such line, it says that it doesn't know this version.
- A login comes back because Chromium NX keeps its files in a disk image, `profile.ext4`. The app reads the cookies there when it starts next, only
  for the site it was asked about, once, and never writes to the image. They are encrypted with the key that Chromium uses on every system without a
  safe place for passwords, so that is no protection we go around.
- Cookies that end with the browser are not in the image. Such a login can't be taken over.
- Reading needs the libraries `ext4-view` and `aes` (MIT or Apache-2.0). Chromium NX has parts under the GPL: it is only started.
- (2027-01-02) On a console, Chromium NX opened a page from Asobiyomi. Since then "Open the web page" is there for everyone. Only a login in the
  console's own browser is still a trial in Settings > Developer. Taking over a login is not tried on a console yet.
