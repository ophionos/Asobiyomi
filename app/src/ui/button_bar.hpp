// Adapted from borealis's Hints (Apache-2.0). What each button does, at the bottom of a screen. borealis's own builds everything anew whenever the focus moves, on every open
// screen: that made each step through a list slow. This one keeps its views and changes what is different.
#pragma once

#include <borealis.hpp>
#include <vector>

class ButtonBar : public brls::Box
{
  public:
    ButtonBar();
    ~ButtonBar() override;

    // From now on borealis's screens have this one. After the window is there: it brings borealis's own.
    static void use();

  private:
    class Button;
    void update();

    std::vector<Button*> buttons;
    brls::VoidEvent::Subscription subscription;
};
