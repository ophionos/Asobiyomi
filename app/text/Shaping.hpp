#pragma once

#include <cstddef>
#include <functional>
#include <string>
#include <vector>

#include "../replacements/shaped_text.h"

// Text whose letters join, move or run from the right: Arabic, Hebrew and the scripts of India and Sri Lanka. Which letters a line has from
// left to right comes from SheenBidi (Unicode's rules), which shape each has from HarfBuzz and a font for each script. Other texts
// don't come here: nanovg draws them letter by letter as before. Main thread only.
namespace text
{

struct ScriptFont
{
    const void* data = nullptr; // stays in memory for as long as the app runs
    std::size_t size = 0;
    int id = -1; // nanovg's number of it
};

// How to load a font, "Arabic" for example. Each is asked for once, when the first text needs it.
void useFonts(std::function<ScriptFont(const std::string& script)> load);

// The same as in TextShaper.
const std::vector<ShapedPiece>& shape(const char* text, const char* end, bool drawn, int fromRight);
bool runsFromRight(const char* text, const char* end);

// Does a font for its script have this letter?
bool has(unsigned int letter);

} // namespace text
