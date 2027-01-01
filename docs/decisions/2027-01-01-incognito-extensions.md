# An extension stays incognito until someone switches it off

(2027-01-01) Mihon keeps a list of packages (#116). We also note their sources, because downloaded chapters can be read after the extension was removed:
without that, reading them would suddenly leave a trace. The list stands beside the settings in `settings.json`, so that "Reset settings" after a crash doesn't empty it without a word.

While any extension is incognito, the interface's menus and messages go to the log without names, for all sources: they don't know whose name they show. The core
knows, and leaves out only what belongs to that extension.
