# W225 Tabs in the title bar, and the chapter in the button

Status: done · Size: S · Needs: - · Who: AI, asked for by the owner

## Goal

A source shows more covers, and "Continue" says itself where it goes on.

## Do

- Popular, Latest and Search at the right of a source's name. When they don't fit, only the open one and "…", which opens the menu
- They end where the covers and the line under the title end
- The chapter and page inside the button "Start reading" or "Continue", on a second line, centred

## Not here

- Other screens' buttons

## Done when

- [x] All scripts in `tests/screens` pass, and the pictures look right, in the light and the dark look

## Good to know

- borealis's frame has a box for this at the right of its title.

## Result

Done as asked. Two whole rows of covers fit now. A long chapter name is shortened, never the page number. The folded tabs were looked at
once with an invented long name: no source in the tests has one.

Not tested: a finger on the console.
