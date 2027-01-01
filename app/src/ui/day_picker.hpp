// Asks for a day, with a few presses on a controller.
#pragma once

#include <functional>
#include <string>

namespace day_picker
{

// Days are written like "2026-12-31". As words, in the way that the user chose for dates.
std::string shown(const std::string& day);
// Today, yesterday, or the year, the month and the day one after the other. Never one that is still to come. `now`: the day that is chosen,
// or empty. With `removable`, "no date" is offered too, which is an empty text.
void ask(const std::string& title, const std::string& now, bool removable, std::function<void(std::string)> chosen);

} // namespace day_picker
