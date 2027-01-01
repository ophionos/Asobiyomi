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
    // The rows about categories. All but the first are there only if there are any.
    void sortCategories();
    void chooseForNew();
    brls::View* whenToCheck();
    void saySkipped();
    void chooseSkipped();
    // Categories to include or leave out, for one of the two settings that need them.
    void chooseWhich(const std::string& title, const std::string& key);
    brls::View* lookCell();
    static inline SettingsTab* open = nullptr;
    brls::View* look;
    brls::Box* box;
    brls::DetailCell* used;
    brls::DetailCell* skipped;
    brls::DetailCell* downloads;
    Json all = Json::array(); // the categories
    brls::DetailCell *categories, *forNew, *checked, *fetched;
    brls::View* numbers;
    brls::Label* backups;
};
