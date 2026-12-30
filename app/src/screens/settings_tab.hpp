#pragma once

#include "screen.hpp"

class SettingsTab : public Tab
{
  public:
    SettingsTab();

  private:
    void space();
    brls::Box* box;
    brls::DetailCell* used;
};
