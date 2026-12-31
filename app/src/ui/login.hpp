// Logging in to a source's site with a browser that isn't ours: the console's, or on a PC the user's (crates/asobi-core/src/login.rs).
#pragma once

#include <cstdint>
#include <functional>
#include <string>

#include "../core.hpp"

namespace login
{

// Off until it has been tried on a console (#29): a file `login` in the app's folder turns it on.
void start(const std::string& folder);
bool offered();

// Opens the site in the browser. `done` runs when that has ended, whether or not anyone logged in: only the source can tell.
void open(core::Requests& requests, int64_t source, std::function<void()> done);

} // namespace login
