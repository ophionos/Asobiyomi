// Choosing the categories of one or several manga.
#pragma once

#include <functional>
#include <vector>

#include "../core.hpp"

namespace categories
{

// Lists the categories; X, with the words `yes`, takes what was chosen, and B leaves everything as it was. `done` gets the
// categories to put the manga into and to take them out of. `none` runs instead when there are no categories.
void choose(core::Requests& requests, const std::vector<int64_t>& manga, const std::string& yes,
    std::function<void(const core::Json& add, const core::Json& remove)> done, std::function<void()> none);

// The same for a manga that is about to be added to the library. `done` runs at once if there are no categories or if the settings
// have one for all new manga, and not at all if the user cancels.
void chooseForNew(core::Requests& requests, int64_t manga, std::function<void(const core::Json& add, const core::Json& remove)> done);

// The setting for new manga: a category, or one of these.
constexpr const char* FOR_NEW = "category_for_new";
constexpr int64_t ASK = -1, NONE = 0;

} // namespace categories
