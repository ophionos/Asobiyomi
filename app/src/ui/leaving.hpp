// Closing the app, which asks first, and starting it again.
#pragma once

#include <string>

namespace leaving
{

// The question. Cancel, or B, goes back to where it was asked.
void ask();
// From now on + asks it on every screen, menu and question.
void usePlus();

// Whether the Homebrew Menu's loader can start the app again after it has closed.
bool canRestart();
// Closes the app without a question, and starts it again if that is possible.
void restart();
// Closes the app without a question, and starts another program with one argument: both are paths on the SD card. False if that is impossible.
bool startOther(const std::string& program, const std::string& argument);
// When everything is closed: tells the loader what to start, if one of these was called.
void startNext();

} // namespace leaving
