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

} // namespace categories
