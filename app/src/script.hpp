// Presses buttons by itself, for tests on a PC and in the emulator: a file `script` in the app's folder (docs/TESTING.md).
//
//   press A            one button: A B X Y L R ZL ZR + - up down left right
//   type some text     what the next keyboard answers
//   wait some words    until a line with these words is in the log, since the last press
//   picture name       waits a moment, for whoever takes pictures of the screen
//   sleep 500          milliseconds
//   quit
#pragma once

#include <borealis.hpp>
#include <optional>
#include <string>

namespace script
{

void start(const std::string& path);
// Once a frame.
void poll();
// Every line that goes to the log.
void heard(const std::string& line);
std::optional<std::string> typed();

// Whether a "press" holds this button right now, for screens that read the controller themselves.
bool holds(brls::ControllerButton button);

} // namespace script
