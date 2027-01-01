// The user's settings. The core keeps them in settings.json.
#pragma once

#include <string>

#include "core/AppConfig.hpp"
#include "core.hpp"

namespace settings
{

// Asks the core for them; `ready` runs when they are here.
void load(std::function<void()> ready);
void stop();
// Back to how the app came.
void reset();

core::Json get(const std::string& key, const core::Json& otherwise);
void set(const std::string& key, const core::Json& value);

// Languages of sources to show. "all" means a source with every language in one.
std::vector<std::string> languages();
bool showsLanguage(const std::string& code);

// Whether the whole app shows only what is on the card. MainScreen::showOnlyDownloaded changes it.
bool downloadedOnly();

snx::core::ReaderSettings reader();

} // namespace settings
