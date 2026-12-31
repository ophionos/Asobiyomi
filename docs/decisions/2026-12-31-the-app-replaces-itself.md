# The app replaces itself while it closes

(2026-12-31, the owner decided when it looks and that a checksum is enough for now; the rest is ours) The app looks for a newer release only when
asked, in the settings. A checksum shows a damaged file, not a stranger in the GitHub account: whether updates need a signature is a question for #22.

A running app reads its pictures and texts from its own file, and the console's rename doesn't replace a file. So the checked release waits beside
the app as `asobiyomi.nro.new`, and the swap happens at the end, when the app has let go of its file. The old one is not deleted but renamed to
`asobiyomi-before-update.nro`. It ends in `.nro` on purpose: the Homebrew Menu shows it, so there is something whole to start after a power
cut at any moment, and also when the new version turns out not to start. The new version removes it after 20 seconds without a crash.
The version before, when started, finishes a swap that was cut short.

An update that was fetched but not swapped, because the console was switched off, is thrown away at the next start: by then the user may
have copied another version there.

The emulator starts an app without telling it which file it is, and can't start another one after it. So tests name the file themselves
(`test-sites/own-file`), and the restart is only seen on a console.
