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
// The same, but each may be left open, wanted or unwanted: 0, 1 or 2. A goes from one to the next.
void chooseStates(const std::string& title, const std::vector<std::string>& values, std::vector<int> states,
    std::function<void(std::vector<int>)> chosen);
// Whether something is so for all, for some or for none of what was picked. A goes from one to the next; "some" is only there if it was so.
// X, with the words `yes`, takes what was chosen, and B leaves everything as it was.
enum class Part
{
    None,
    Some,
    All
};
void chooseParts(const std::string& title, const std::vector<std::string>& values, std::vector<Part> parts, const std::string& yes,
    std::function<void(std::vector<Part>)> chosen);
// A question, answered with `yes` or Cancel.
void ask(const std::string& question, const std::string& yes, std::function<void()> run);
// A question with several answers beside Cancel. borealis has room for two.
void ask(const std::string& question, std::vector<Choice> answers);
void inform(const std::string& text);
// A few seconds at the bottom of the screen.
void message(const std::string& text);
// The keyboard. `done` doesn't run when it is cancelled.
void keyboard(const std::string& title, const std::string& text, std::function<void(std::string)> done, const std::string& hint = "");

} // namespace popups
