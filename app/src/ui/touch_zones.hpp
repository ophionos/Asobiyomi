// What a tap in the reader does, chosen from pictures of the screen.
#pragma once

#include <functional>
#include <string>

#include "core/ReaderMath.hpp"

namespace touch_zones
{

// As the settings say, for pages or for long strips.
snx::core::TapRules chosen(bool strip);
std::string name(snx::core::TapRules rules);
// `changed`: after each change, which is stored already.
void choose(bool strip, std::function<void()> changed);

} // namespace touch_zones
