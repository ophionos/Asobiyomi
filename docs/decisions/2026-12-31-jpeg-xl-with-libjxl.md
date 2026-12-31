# JPEG XL with libjxl

(2026-12-31) Pages in this format showed an error. libjxl is by the authors of the format. We take its newest version, because our images
come from strangers and older ones had holes. Only the decoder is built, from the list of files that libjxl keeps
(`app/suwayomi/images.cmake`): without the way back to a JPEG and without notes about the picture, it needs neither Brotli nor a colour
library. What it takes of memory is counted and limited, because a file's header doesn't tell: a page that was stored without loss needs
three times the memory of the page itself. Like AVIF, a page is always decoded at full size. The app gets 0.5 MB larger.
