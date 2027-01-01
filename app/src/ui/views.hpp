// The ways to show manga: compact grid, comfortable grid or list, and in the library covers alone. As in Mihon the
// library has its own, and all sources share one.
#pragma once

#include <vector>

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
// Asks the user, and shows `list` that way. The list must live as long as the menu. `also`: more entries below the ways.
void choose(const char* setting, List* list, const std::vector<popups::Choice>& also = {});

// How many manga of the library are side by side in a grid. 0: as many as fit.
int columns();
void chooseColumns(List* list);

} // namespace views
