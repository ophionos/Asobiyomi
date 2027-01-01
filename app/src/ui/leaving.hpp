// Closing the app, which asks first, and starting it again.
#pragma once

#include <cstdint>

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
// Closes the app without a question, and starts another title of the HOME menu.
void startTitle(uint64_t title);
// When everything is closed: starts what one of these two wanted.
void startNext();

} // namespace leaving
