// Menus, questions and short messages over a screen.
#pragma once

#include <functional>
#include <string>
#include <vector>

namespace popups
{

struct Choice
{
    std::string label;
    std::function<void()> run;
};

// Closes, then runs what was chosen.
void menu(const std::string& title, std::vector<Choice> choices, int selected = -1);
// One of several values.
void choose(const std::string& title, const std::vector<std::string>& values, int selected, std::function<void(int)> chosen);
// Any number of them. `chosen` runs when it closes.
void chooseMany(const std::string& title, const std::vector<std::string>& values, std::vector<bool> on,
    std::function<void(std::vector<bool>)> chosen);
// A question, answered with `yes` or Cancel.
void ask(const std::string& question, const std::string& yes, std::function<void()> run);
void inform(const std::string& text);
// A few seconds at the bottom of the screen.
void message(const std::string& text);
// The keyboard. `done` doesn't run when it is cancelled.
void keyboard(const std::string& title, const std::string& text, std::function<void(std::string)> done);

} // namespace popups
