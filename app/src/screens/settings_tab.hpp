#pragma once

#include "screen.hpp"

class SettingsTab : public Tab
{
  public:
    SettingsTab();
    ~SettingsTab() override;
    void refresh() override;

  private:
    void space();
    brls::View* lookCell();
    static inline SettingsTab* open = nullptr;
    brls::View* look;
    brls::Box* box;
    brls::DetailCell* used;
    brls::DetailCell* downloads;
    brls::Label* backups;
};
