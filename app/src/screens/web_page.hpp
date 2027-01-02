// The page of a source, a manga or a chapter on the web, for what an extension leaves to a browser: as a QR code for a phone, and in a
// browser that isn't ours: the console's for a login, or Chromium NX if it is installed. (crates/asobi-core/src/web.rs, login.rs and chromium.rs)
#pragma once

#include <functional>
#include <string>

#include "screen.hpp"

namespace web
{

// The switch in Settings > Developer for a login in the console's own browser. Off: no console is known where that works (#29).
inline const std::string SETTING = "browser";
// A browser may help where this went wrong.
bool helps(const std::string& error);
// What extensions ask for in so many words, and not a fault.
bool asked(const std::string& error);

// `what`: a `source`, a `manga` or a `chapter`, each with its id. With `keep`, the browser goes through the app, so that a login there counts
// for the extension; `done` runs when it has closed.
void open(const Json& what, bool keep = false, std::function<void()> done = nullptr);
// When the app starts: what the user did in Chromium NX meanwhile counts for the extension (crates/asobi-core/src/chromium.rs).
void takeLogin();
// Adds a button for that to an error that is already shown.
void offer(StatusView* status, const Json& event, const Json& what, bool keep, std::function<void()> retry);

} // namespace web
