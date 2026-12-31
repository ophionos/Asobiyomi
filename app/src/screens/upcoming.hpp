#pragma once

#include "screen.hpp"

// On which day the next chapter of each manga in the library is likely to come.
class UpcomingScreen : public Screen
{
  public:
    UpcomingScreen();
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void show(const Json& event);

    std::vector<int64_t> manga; // for each row; 0 for the name of a day
    List* list        = nullptr;
    Switcher* place   = nullptr;
    brls::Label* note = nullptr;
};
