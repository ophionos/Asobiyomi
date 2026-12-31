# W220 A review before the first run

Status: done · Size: M · Needs: W219 · Who: AI

## Goal

The whole code was read once more for mistakes before it goes on a real Switch, and what was found is repaired.

## Do

- Review everything in the pull request, first for what could harm the console, the card or the user's data.
- Repair what is real, each with a test where one is possible.

## Not here

- What only a console can show (W218), and a review by another person (W216).

## Done when

- [x] Every finding is repaired, or it is written here why not.
- [x] All tests, the scripts on a PC, and the scripts in the emulator pass.

## Result

18 mistakes found, 17 by reading and one by the new script. All are repaired.

Could crash or lose something:
- Two crashes when a screen changed while a menu or message lay over it: a source that was still loading, and a source's settings.
- A power cut while a file was replaced could lose the settings, the cookies, the stores or an extension. The next start finishes it.
- An update that failed made the installed version unusable until a restart.
- A setting changed just before leaving could be lost, and changing tabs stopped installs without a word.

Did not work as it should:
- Cookies that a site sets while it redirects, as many logins do, were lost (D31).
- An extension that could not start gave no answer: the screen loaded for good.
- JPEGs with harmless oddities were called broken.
- One failure could leave a source's covers without the headers they need until a restart.
- Other image settings had no effect on chapters that were opened before.
- A store removed while it was asked came back.
- Languages outside a fixed list, such as Danish, could not be chosen.
- Smaller ones on the screens: the place in the search results was lost, several filter screens opened at once, settings jumped to the
  end of the list, "Go to page" read past its list, and a store that doesn't answer was shown as program text.
- The diagnostics' live test ran extension files that the user had not allowed.

All tests, all 11 scripts on a PC, and the scripts, the diagnostics and the network test in the emulator pass. One emulator run
failed first: two scripts pressed A before the chapters were there. They wait for them now.

Tests: 10 new ones in Rust, one in C++ for JPEGs, and `tests/screens/04b-in-a-hurry.txt`, a user who doesn't wait. The refused setting was
tried by hand with a core that refuses all.

Not tested: a site that really needs a login, a thread that can't start for lack of memory, and a power cut on a console. "Go to page"
from the end screen and leaving in the very moment of a change were only read, not tried.
