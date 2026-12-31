# W228 The logo

Status: done · Size: S · Needs: - · Who: AI, asked for by the owner

## Goal

The app has its own icon in the Homebrew Menu, not the default one.

## Do

- The logo the owner chose (D40), as a drawing and as the picture the Switch wants: a JPEG of 256 by 256
- The app file carries it, and the README shows it

## Not here

- The logo on the app's own screens

## Done when

- [x] `switch/check-nro.py` finds exactly our icon in the built app

## Good to know

- Make the JPEG again after a change of `app/icon/asobiyomi.svg`: render it in a browser at 1024 by 1024, shrink it to 256, and save it
  as a baseline JPEG, without transparency.

## Result

Done as described. The build on GitHub found our icon in `asobiyomi.nro`, and the tests on a PC pass.

Not tested: how it looks in the Homebrew Menu on a real Switch. Not checked: whether another project has a similar logo, which belongs
to the check of the name before the repository goes public.
