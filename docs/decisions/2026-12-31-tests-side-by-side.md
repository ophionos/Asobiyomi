# Tests run side by side, and drafts walk through a few screens

(2026-12-31) The PC tests took 7.5 minutes, 5 of them for the walk through the screens. Its scripts waited for each other: most go on with
what 01-first-steps and 02-reading leave. Now `make-read-library` makes that in 2 seconds through the core. The two scripts still run, and
`tools/check-prepared.py` fails when they leave a different library or settings, so the shortcut can't become wrong unnoticed.

With nobody waiting, one machine was too busy for all of them: a tap came before a swipe had ended, and a test of smoothness failed.
So two machines share the scripts, each runs fewer at once, and `# alone` keeps what measures smoothness by itself.

A draft walks through a few important screens, for a quick answer. All of them follow when it is ready, and again on `main`. Choosing
screens by the files that changed was turned down: they share so much code that a fault would slip through.
