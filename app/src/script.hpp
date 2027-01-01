// Presses buttons by itself, for tests on a PC and in the emulator: a file `script` in the app's folder (docs/TESTING.md).
//
//   press A            one button: A B X Y L R ZL ZR + - up down left right
//   choose some words  the entry or setting with this name, in the menu or screen that is open: goes there with up and down, then A
//   go to some words   the same without A
//   type some text     what the next keyboard answers
//   wait some words    until a line with these words is in the log, since the last press
//   picture name       waits a moment, for whoever takes pictures of the screen
//   tap 640 360        the same for a finger, on a screen of 1280 x 720. swipe 640 600 640 200
//   phone right        whoever takes pictures sends a login to the page of the login screen, as from a phone. Or phone wrong
//   frames name        from one of these to the next, how long the frames took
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
