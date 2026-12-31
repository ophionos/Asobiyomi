# Animated pages play while they are on screen

(2026-12-31) A page that is an animation is decoded one picture ahead (`app/suwayomi/image/Animation.hpp`), on the threads that decode
pages. Holding all pictures would be simpler, but one page of 50 pictures would fill the memory for pages. It plays as often as the file
says. Leaving the page stops it, and coming back starts it again, as in a browser. In a long strip only what is on screen moves, and never
in a frame in which a tile goes to the graphics chip: borealis waits for the chip each time. An animation that would need too much memory
shows its first picture. Covers stay still.
