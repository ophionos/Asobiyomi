#pragma once

#include "core.hpp"

// The fonts, and which letters they lack. The console's own come first; ours have what those don't (D35).
namespace letters
{

// Before the window is made.
void chooseFont();
// Once the window is there.
void addFonts();
// Writes letters that no font has to the log, each once: they show as a box.
void check(const core::Json& answer);

} // namespace letters
