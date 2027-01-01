# How the reader changes colors

(2027-01-01, #108) Turning a page must stay quick, so nothing here costs the interface time.

- **Tint and inverted colors** are rectangles that the graphics chip mixes with what is there: multiplied with it, or taken from white. No
  picture changes, and they work at once. Inverted are only the pages, so that a black background stays black. The tint lies over everything.
- **Grayscale** can't be mixed like that: each channel would need the two others. A change of borealis's drawing program would do it, but no
  PC test sees the one for the Switch. So the color is taken out on the threads that decode, and memory keeps both kinds apart. On a PC it takes
  7 ms for a page of 1280 x 1843, four times as long as copying it: too much for the interface's thread on a console, little beside decoding.
  Switching it loads the pages on the screen again.
- **Four tints with a strength** instead of Mihon's sliders for red, green, blue and strength.

With 20 turns each, no frame took longer than 20 ms on a PC, with and without them.
