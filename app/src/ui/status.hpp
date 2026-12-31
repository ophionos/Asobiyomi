// What a screen shows when it has no list to show: loading, an error with Retry, or what to do next.
#pragma once

#include <borealis.hpp>
#include <functional>
#include <string>

#include "../core.hpp"

class StatusView : public brls::Box
{
  public:
    StatusView();
    void loading();
    // `where` names the screen in the log.
    void error(const std::string& where, const core::Json& event, std::function<void()> retry);
    // With a button if `action` has a label.
    void message(const std::string& title, const std::string& text, const std::string& action = "", std::function<void()> run = nullptr);
    // A second button below that one, until this shows something else.
    void also(const std::string& action, std::function<void()> run);
    brls::View* getDefaultFocus() override;

    // What gets the focus while this is hidden.
    brls::View* instead = nullptr;

  private:
    void show(const std::string& title, const std::string& text, const std::string& action, std::function<void()> run);

    brls::Label* title;
    brls::Label* text;
    brls::Button* button;
    brls::Button* second;
    std::function<void()> run, runSecond;
};

// A place for a status or the content, one at a time. The focus moves along when it was in here.
class Switcher : public brls::Box
{
  public:
    // Owns `content`.
    explicit Switcher(brls::View* content);
    void showContent();
    void draw(NVGcontext* vg, float x, float y, float width, float height, brls::Style style, brls::FrameContext* ctx) override;
    StatusView* status();

  private:
    void swap(brls::View* from, brls::View* to);

    StatusView* statusView;
    brls::View* content;
};

bool isInside(brls::View* view, const brls::View* parent);
