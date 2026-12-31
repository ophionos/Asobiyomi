# Languages

English is the only language at first. Everything is built so that a translator only has to add files.

## Files

```
app/resources/i18n/en-US/library.json     one file for each part of the app
app/resources/i18n/en-US/reader.json
app/resources/i18n/pt-PT/library.json     a translation: the same names and keys
```

This is borealis's own format. A label is found by file and key: `"library/empty/title"_i18n` in C++, `@i18n/library/empty/title`
in a layout. At its start the app takes the language chosen in the settings, else the console's, else one of the same family (`fr` for `fr-CA`),
else `en-US` (`app/src/language.cpp`). A label that a translation lacks is shown in English. The setting appears once there is a second language.

## To add a translation

1. Copy `app/resources/i18n/en-US` to a folder with your language's code: `fr`, `de`, `es`, `pt-BR`, `ru`, `zh-Hans`...
2. Translate the texts on the right, never the names on the left. Leave out what you don't want to translate: it stays English.
3. `app.json`: `language` is your language's own name for itself. `dates.json`: `date` is how a date is written (`%d.%m.%Y`; `MONTH` is the
   name of the month), and `decimal` the sign between 1 and 5 in 1.5.
4. Keep every `{}`: a number or a name goes there. If there are several, their order stays, or write `{0}` and `{1}` to swap them.
5. An amount has as many forms as your language needs, for example `one`, `few` and `many` in Russian.
6. Run `tools/check-labels.py`. It names what is missing or wrong.

Letters must be in the app's fonts (D35, `app/text`). A language that runs from the right would also need mirrored screens: not done yet.

## Rules

1. No text for the user in C++, Rust or a layout. Log lines are not for the user: they stay in English, in the code.
2. The core sends a code and the facts (`{"error": "store_unreachable", "host": "..."}`). The interface turns it into words.
3. One label is one whole sentence, with named or numbered places for values. Never join pieces: word order differs.
4. Amounts have their own labels: `chapters.one`, `chapters.other`. borealis has no plural rules, so our helper picks the form
   (`app/text/Languages.cpp`), and a language can add `zero`, `two`, `few` and `many`.
5. Leave room: many languages need a third more space than English. Long labels wrap or scroll; they are never cut off.
6. Dates, times and numbers follow the language through one helper.
7. What comes from an extension (titles, filters, settings) is shown as it is.

## Check

`tools/check-labels.py` runs with the PC tests. It fails for a label that is used but missing in English, one that is never
used, and a translation whose places for values differ. It also fails for an amount that lacks a form. It lists what a translation lacks, without failing.

`LONG=1 tools/test-screens.sh` walks through the screens in a made-up language, `qps`: each text a third longer, between ⟦ and ⟧. It lists those
that are cut off, and in the pictures a text without brackets doesn't come from the files.
