// The ways to show manga: compact grid, comfortable grid or list. As in Mihon the library has its own, and all sources share one.
#pragma once

#include <optional>

#include "list.hpp"
#include "popups.hpp"

namespace views
{

// The settings that keep them.
inline constexpr const char* LIBRARY = "library_view";
inline constexpr const char* SOURCES = "source_view";

List::Shape saved(const char* setting);
// The same as a word, for the log.
std::string name(const char* setting);
// Asks the user, and shows `list` that way. The list must live as long as the menu. `also`: one more entry below the ways.
void choose(const char* setting, List* list, std::optional<popups::Choice> also = {});

} // namespace views
