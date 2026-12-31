// The app's colors: as the console is, light, dark, or black.
#pragma once

#include <string>

namespace look
{

// The numbers in the setting "look".
enum Look
{
    AsConsole,
    Light,
    Dark,
    Black
};

// Once, before anything is shown: the settings come from the core only later, and another look until then would flash. `folder` has the
// settings' file.
void start(const std::string& folder);
// What is on screen keeps its colors: it must be made anew (MainScreen::rebuild).
void use(int look);

} // namespace look
