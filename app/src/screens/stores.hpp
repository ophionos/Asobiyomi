#pragma once

#include "screen.hpp"

// The stores that the user has added.
class StoresScreen : public Screen
{
  public:
    StoresScreen();
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void add(const std::string& before);
    void remove(size_t index);

    Json stores     = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};
