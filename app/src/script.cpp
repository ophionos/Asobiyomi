#include "script.hpp"

#include <borealis.hpp>
#include <chrono>
#include <deque>
#include <fstream>
#include <set>

#include "core.hpp"
#include "ui/popups.hpp"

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

// The English words of a line in the made-up language (tools/make-long-labels.py): scripts wait for those.
static std::string plain(std::string line)
{
    static const std::pair<const char*, const char*> LETTERS[] = { { "à", "a" }, { "é", "e" }, { "ï", "i" }, { "ö", "o" }, { "û", "u" }, { "Å", "A" },
        { "É", "E" }, { "Î", "I" }, { "Õ", "O" }, { "Ü", "U" }, { "ç", "c" }, { "ñ", "n" }, { "š", "s" }, { "ž", "z" }, { "⟦", "" } };
    for (const auto& [from, to] : LETTERS)
        for (size_t at = 0; (at = line.find(from, at)) != std::string::npos; at += strlen(to))
            line.replace(at, strlen(from), to);
    for (size_t at = 0; (at = line.find(" ¦", at)) != std::string::npos;)
        if (const size_t end = line.find("⟧", at); end != std::string::npos)
            line.erase(at, end + strlen("⟧") - at);
        else
            break;
    return line;
}

void heard(const std::string& line)
{
    if (!steps.empty())
        lines.push_back(brls::Application::getLocale() == "qps" ? plain(line) : line);
}

std::optional<std::string> typed()
{
    return std::exchange(text, std::nullopt);
}

// With the made-up language (tools/make-long-labels.py) each of our labels stands in ⟦ ⟧: writes which ones on this screen are cut off.
static void findCutLabels(brls::View* view, const std::string& picture)
{
    static std::set<std::string> told;
    if (view->getVisibility() != brls::Visibility::VISIBLE)
        return;
    if (auto* label = dynamic_cast<brls::Label*>(view))
    {
        const std::string words = label->getFullText();
        if (words.rfind("⟦", 0) != 0)
            return;
        // In a row or cell that takes the focus, a long text scrolls while it has it.
        for (brls::View* around = view->getParent(); around; around = around->getParent())
            if (around->isFocusable() && !dynamic_cast<brls::Button*>(around))
                return;
        NVGcontext* vg = brls::Application::getNVGContext();
        float line[4], box[4];
        nvgSave(vg);
        nvgFontFaceId(vg, label->getFont());
        nvgFontSize(vg, label->getFontSize());
        nvgTextLineHeight(vg, label->getLineHeight());
        nvgTextAlign(vg, NVG_ALIGN_LEFT | NVG_ALIGN_TOP);
        nvgTextBounds(vg, 0, 0, words.c_str(), nullptr, line);
        nvgTextBoxBounds(vg, 0, 0, label->getWidth(), words.c_str(), nullptr, box);
        nvgRestore(vg);
        const bool wide = line[2] - line[0] > label->getWidth() + 1, high = box[3] - box[1] > label->getHeight() + 2;
        const bool outside = label->getX() < 0 || label->getX() + label->getWidth() > brls::Application::contentWidth + 1;
        if (((wide && high) || outside || words.find("⟧") == std::string::npos) && told.insert(words).second)
            core::log("cut off in " + picture + ": " + words);
        return;
    }
    if (auto* box = dynamic_cast<brls::Box*>(view))
        for (brls::View* child : box->getChildren())
            findCutLabels(child, picture);
}

static void tellCutLabels(const std::string& picture)
{
    const auto screens = brls::Application::getActivitiesStack();
    if (brls::Application::getLocale() == "qps" && !screens.empty() && screens.back()->getContentView())
        findCutLabels(screens.back()->getContentView(), picture);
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

static void findCells(brls::View* view, std::vector<std::pair<brls::View*, std::string>>& cells)
{
    if (view->getVisibility() != brls::Visibility::VISIBLE)
        return;
    if (auto* cell = dynamic_cast<brls::DetailCell*>(view))
        cells.emplace_back(cell, cell->title->getFullText());
    else if (auto* box = dynamic_cast<brls::Box*>(view))
        for (brls::View* child : box->getChildren())
            findCells(child, cells);
}

// How many steps down from the focus (up, if below zero) the entry with this name is.
static std::optional<int> wayTo(const std::string& name)
{
    const auto is = [&name](const std::string& label) { return (brls::Application::getLocale() == "qps" ? plain(label) : label) == name; };
    brls::View* focus  = brls::Application::getCurrentFocus();
    const auto screens = brls::Application::getActivitiesStack();
    if (!focus || screens.empty() || focus->getParentActivity() != screens.back())
        return std::nullopt;
    // A menu makes cells only for what it shows, and knows all its entries.
    if (const auto* cell = dynamic_cast<brls::RadioCell*>(focus))
    {
        const auto& labels = popups::entries();
        for (size_t i = 0; i < labels.size(); i++)
            if (is(labels[i]))
                return static_cast<int>(i) - static_cast<int>(cell->getIndexPath().row);
        return std::nullopt;
    }
    std::vector<std::pair<brls::View*, std::string>> cells;
    findCells(screens.back()->getContentView(), cells);
    std::optional<int> from, to;
    for (size_t i = 0; i < cells.size(); i++)
    {
        if (cells[i].first == focus)
            from = static_cast<int>(i);
        if (!to && is(cells[i].second))
            to = static_cast<int>(i);
    }
    return from && to ? std::optional(*to - *from) : std::nullopt;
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
    else if (verb == "choose" || verb == "go")
    {
        if (brls::Application::isInputBlocks())
            return;
        const auto way = wayTo(verb == "go" ? rest.substr(3) : rest); // "go to"
        if (!way)
        {
            // It may still be opening.
            if (now > deadline)
                stop("FAILED script: nothing here is called \"" + rest + "\"");
            return;
        }
        steps.pop_front();
        if (verb == "choose")
            steps.push_front("press A");
        for (int i = 0; i < std::abs(*way); i++)
            steps.push_front(*way > 0 ? "press down" : "press up");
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
        tellCutLabels(rest);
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
