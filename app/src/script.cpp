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
static Clock::time_point next, deadline, frame;
static bool timing    = false;
static int frames     = 0, slow = 0;
static double longest = 0;
static brls::ControllerButton pressed = brls::_BUTTON_MAX;

void start(const std::string& path)
{
    std::ifstream file(path);
    for (std::string line; std::getline(file, line);)
        if (!line.empty() && line[0] != '#')
            steps.push_back(line);
    deadline = Clock::now() + PATIENCE;
#ifndef __SWITCH__
    // As on the console. A virtual screen doesn't hold the app back: it drew over 300 a second, and scripts had no room side by side.
    if (!steps.empty())
        brls::Application::setLimitedFPS(60);
#endif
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

bool holds(brls::ControllerButton button)
{
    switch (pressed)
    {
        case brls::BUTTON_NAV_UP:
            return button == brls::BUTTON_UP;
        case brls::BUTTON_NAV_DOWN:
            return button == brls::BUTTON_DOWN;
        case brls::BUTTON_NAV_LEFT:
            return button == brls::BUTTON_LEFT;
        case brls::BUTTON_NAV_RIGHT:
            return button == brls::BUTTON_RIGHT;
        default:
            return button == pressed;
    }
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
    if (timing)
    {
        const double ms = std::chrono::duration<double, std::milli>(now - frame).count();
        frames++;
        slow += ms > 20;
        // With its number, to find what it was: always the same frame, or any?
        if (ms > 100)
            core::log(fmt::format("slow frame: {}, {:.0f} ms", frames, ms));
        longest = std::max(longest, ms);
    }
    frame = now;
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
    else if (verb == "never")
    {
        // Since the last button. "steps of an answer": one kept the interface busy for longer than a frame (core.cpp).
        for (const std::string& line : lines)
            if (line.find(rest) != std::string::npos)
                return stop("FAILED script: \"" + line + "\"");
    }
    else if (verb == "press")
    {
        // While a screen fades in, borealis ignores buttons.
        if (brls::Application::isInputBlocks())
            return;
        lines.clear();
        pressed = button(rest);
        brls::Application::onControllerButtonPressed(pressed, false);
        // Let go of it for a frame or two before the next step.
        steps.front() = "release";
        next          = now + std::chrono::milliseconds(80);
        return;
    }
    else if (verb == "repeat")
    {
        // "repeat 5 press right"
        const size_t space = rest.find(' ');
        const int count    = std::stoi(rest);
        steps.pop_front();
        if (count > 1)
            steps.push_front("repeat " + std::to_string(count - 1) + rest.substr(space));
        steps.push_front(rest.substr(space + 1));
        return;
    }
    else if (verb == "release")
    {
        pressed = brls::_BUTTON_MAX;
        pause   = std::chrono::milliseconds(40);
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
    else if (verb == "tap" || verb == "swipe" || verb == "phone")
    {
        if (brls::Application::isInputBlocks())
            return;
        core::log(verb + " " + rest);
        pause = std::chrono::milliseconds(1500);
    }
    else if (verb == "frames")
    {
        // The first one starts counting, the next one tells.
        if (timing)
            core::log(fmt::format("frames: {} {}, {:.0f} ms at most, {} over 20 ms", rest, frames, longest, slow));
        timing = !timing;
        frames = slow = 0;
        longest = 0;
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
