// What the app's screens have in common.
#pragma once

#include <borealis.hpp>
#include <functional>
#include <map>
#include <string>
#include <utility>
#include <vector>

#include "../core.hpp"
#include "../ui/list.hpp"
#include "../ui/popups.hpp"
#include "../ui/status.hpp"
#include "../ui/words.hpp"

using core::Json;

// The one with the focus. borealis keeps the focus of the others to give it back, so their views must stay as they are.
bool isInFront(const brls::Activity* activity);

// A screen with a title, over the one before.
class Screen : public brls::Activity
{
  public:
    explicit Screen(std::string title)
        : title(std::move(title))
    {
    }

    brls::View* createContentView() override
    {
        frame = new brls::AppletFrame(content());
        frame->setTitle(title);
        return frame;
    }

    static void open(Screen* screen) { brls::Application::pushActivity(screen); }

  protected:
    virtual brls::View* content() = 0;

    // A button with its words in the bar at the bottom, which can be touched.
    void button(const std::string& label, brls::ControllerButton which, std::function<void()> run)
    {
        registerAction(label, which, [run](brls::View*) {
            run();
            return true;
        });
    }

    // Other words for a button that does something else now.
    void hint(brls::ControllerButton which, const std::string& label)
    {
        if (std::exchange(hints[which], label) == label)
            return;
        frame->updateActionHint(which, label);
        brls::Application::getGlobalHintsUpdateEvent()->fire();
    }

    // Nothing lies over this screen.
    bool inFront() const { return isInFront(this); }

    // For handlers that may run after the screen has gone.
    std::shared_ptr<bool> alive = std::make_shared<bool>(true);
    std::string title;
    std::map<brls::ControllerButton, std::string> hints;
    brls::AppletFrame* frame = nullptr;
    core::Requests requests;
};

// A tab of the first screen. It is made anew each time it is opened.
class Tab : public brls::Box
{
  public:
    Tab()
    {
        setAxis(brls::Axis::COLUMN);
        setGrow(1);
    }
    // Back from another screen: what it shows may have changed.
    virtual void refresh() { }

  protected:
    void button(const std::string& label, brls::ControllerButton which, std::function<void()> run)
    {
        registerAction(label, which, [run](brls::View*) {
            run();
            return true;
        });
    }

    core::Requests requests;
};

inline bool failed(const Json& event)
{
    return event.value("event", "") == "error";
}
// An answer that only matters when it is an error.
inline void complain(const Json& event)
{
    if (failed(event) && event.value("error", "") != "cancelled")
        popups::message(words::problem(event).title);
}

// Closes all screens above the first one, then runs `then`.
void closeAll(std::function<void()> then);

// The settings' rows are borealis's cells in a column.
brls::ScrollingFrame* column(brls::Box*& inside);
// A long text, in pieces that can have the focus one after the other, so that it can be read with the buttons.
void paragraphs(brls::Box* box, const std::string& text);
brls::Header* heading(const std::string& text);
brls::DetailCell* cell(const std::string& title, const std::string& detail, std::function<void()> run);
