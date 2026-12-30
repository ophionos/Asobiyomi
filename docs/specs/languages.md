# Languages

English is the only language at first. Everything is built so that a translator only has to add files.

## Files

```
app/resources/i18n/en-US/library.json     one file for each part of the app
app/resources/i18n/en-US/reader.json
app/resources/i18n/pt-PT/library.json     a translation: the same names and keys
```

This is borealis's own format. A label is found by file and key: `"library/empty/title"_i18n` in C++, `@i18n/library/empty/title`
in a layout. The app follows the console's language and falls back to `en-US`, label by label.

## Rules

1. No text for the user in C++, Rust or a layout. Log lines are not for the user: they stay in English, in the code.
2. The core sends a code and the facts (`{"error": "store_unreachable", "host": "..."}`). The interface turns it into words.
3. One label is one whole sentence, with named or numbered places for values. Never join pieces: word order differs.
4. Amounts have their own labels: `chapters.one`, `chapters.other`. borealis has no plural rules, so our helper picks the form, and
   a language can add `few` and `many`.
5. Leave room: many languages need a third more space than English. Long labels wrap or scroll; they are never cut off.
6. Dates, times and numbers follow the language through one helper.
7. What comes from an extension (titles, filters, settings) is shown as it is.

## Check

`tools/check-labels.py` (W208) runs with the PC tests. It fails for a label that is used but missing in English, one that is never
used, and a translation whose places for values differ. It lists what a translation lacks, without failing. A made-up language with
longer text (`qps`) shows in the emulator what doesn't fit.
