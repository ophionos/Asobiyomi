#pragma once

#include "screen.hpp"

// How much was read, and of what.
class StatisticsScreen : public Screen
{
  public:
    StatisticsScreen();
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void show(const Json& event);

    List* list      = nullptr;
    Switcher* place = nullptr;
};
