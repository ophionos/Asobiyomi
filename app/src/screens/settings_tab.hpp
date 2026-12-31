#pragma once

#include "screen.hpp"

class SettingsTab : public Tab
{
  public:
    SettingsTab();
    void refresh() override;

  private:
    void space();
    brls::Box* box;
    brls::DetailCell* used;
    brls::DetailCell* downloads;
    brls::Label* backups;
};
