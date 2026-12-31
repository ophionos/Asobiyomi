# Joined letters, and text from the right

Arabic, Hebrew and ten scripts of India and Sri Lanka need more than a font: which shape a letter has depends on its neighbours, and
lines may run from the right. nanovg draws letter by letter and knows neither.

- **HarfBuzz and SheenBidi** do this. FriBidi is under the LGPL, and ICU is many times larger. Both are built into `app/text`.
- **Inside nanovg, not in the screens.** A small patch makes nanovg ask `app/text` for such a text, when it measures, breaks lines and
  draws. So every label works, also those that extensions or later screens bring. Other texts take the old way, unchanged.
- **One font for each script**, 1.5 MB together, read from the card when the first text needs it. They are not in the list of
  fallback fonts (D35): drawn letter by letter they would be no words, and that list has room for 20.
- **The side a text stands on.** A paragraph that starts in Arabic or Hebrew stands on the right, as in Mihon. Names in lists, menus and
  the title bar stay on the left with the rest of the screen, which is in English.
- **Left out:** Burmese, Khmer, Lao and Tibetan. Each would need its font and a line in `Shaping.cpp`.
