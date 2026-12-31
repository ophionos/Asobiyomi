// The language of the app's own texts (docs/specs/languages.md). Not that of manga: those are settings::languages.
#pragma once

#include <string>
#include <vector>

namespace language
{

// Before borealis starts, which then loads the texts: the user's choice, or the best for the console's language.
void choose(const std::string& dataFolder);

// The language the console is set to, whether there is a translation or not.
std::string console();

// The translations there are, in no order: "en-US", "fr"...
std::vector<std::string> all();
// How a translation calls itself: "Français".
std::string nameOf(const std::string& language);

} // namespace language
