#include "script.hpp"

#include <borealis.hpp>
#include <chrono>
#include <deque>
#include <fstream>

#include "core.hpp"

namespace script
{

using Clock = std::chrono::steady_clock;

static constexpr auto PATIENCE = std::chrono::seconds(60);

static std::deque<std::string> steps;
static std::vector<std::string> lines;
static std::optional<std::string> text;
static Clock::time_point next, deadline;

void start(const std::string& path)
{
    std::ifstream file(path);
    for (std::string line; std::getline(file, line);)
        if (!line.empty() && line[0] != '#')
            steps.push_back(line);
    deadline = Clock::now() + PATIENCE;
}

void heard(const std::string& line)
{
    if (!steps.empty())
        lines.push_back(line);
}

std::optional<std::string> typed()
{
    return std::exchange(text, std::nullopt);
}

static brls::ControllerButton button(const std::string& name)
{
    static const std::unordered_map<std::string, brls::ControllerButton> all = {
        { "A", brls::BUTTON_A }, { "B", brls::BUTTON_B }, { "X", brls::BUTTON_X }, { "Y", brls::BUTTON_Y },
        { "L", brls::BUTTON_LB }, { "R", brls::BUTTON_RB }, { "ZL", brls::BUTTON_LT }, { "ZR", brls::BUTTON_RT },
        { "+", brls::BUTTON_START }, { "-", brls::BUTTON_BACK }, { "up", brls::BUTTON_NAV_UP }, { "down", brls::BUTTON_NAV_DOWN },
        { "left", brls::BUTTON_NAV_LEFT }, { "right", brls::BUTTON_NAV_RIGHT }
    };
    const auto found = all.find(name);
    return found == all.end() ? brls::_BUTTON_MAX : found->second;
}

static void stop(const std::string& why)
{
    core::log(why);
    steps.clear();
    brls::Application::quit();
}

void poll()
{
    const auto now = Clock::now();
    if (steps.empty() || now < next)
        return;
    const std::string step = steps.front();
    const std::string verb = step.substr(0, step.find(' '));
    const std::string rest = step.size() > verb.size() ? step.substr(verb.size() + 1) : "";
    auto pause             = std::chrono::milliseconds(0);
    if (verb == "wait")
    {
        const auto has = [&rest](const std::string& line) { return line.find(rest) != std::string::npos; };
        if (std::none_of(lines.begin(), lines.end(), has))
        {
            if (now > deadline)
                stop("FAILED script: waited too long for \"" + rest + "\"");
            return;
        }
        pause = std::chrono::milliseconds(100);
    }
    else if (verb == "press")
    {
        // While a screen fades in, borealis ignores buttons.
        if (brls::Application::isInputBlocks())
            return;
        lines.clear();
        brls::Application::onControllerButtonPressed(button(rest), false);
        pause = std::chrono::milliseconds(120);
    }
    else if (verb == "type")
        text = rest;
    else if (verb == "sleep")
        pause = std::chrono::milliseconds(std::stoi(rest));
    else if (verb == "picture")
    {
        if (brls::Application::isInputBlocks())
            return;
        core::log("picture " + rest);
        pause = std::chrono::milliseconds(2500);
    }
    else if (verb == "quit")
    {
        stop("script finished");
        return;
    }
    else
    {
        stop("FAILED script: unknown step \"" + step + "\"");
        return;
    }
    steps.pop_front();
    next     = now + pause;
    deadline = next + PATIENCE;
}

} // namespace script
