#pragma once

#include "screen.hpp"

class SettingsTab : public Tab
{
  public:
    SettingsTab();
    void refresh() override;

  private:
    void space();
    // The rows about categories. All but the first are there only if there are any.
    void sortCategories();
    void chooseForNew();
    void chooseChecked();
    brls::Box* box;
    brls::DetailCell* used;
    brls::DetailCell* downloads;
    Json all = Json::array(); // the categories
    brls::DetailCell *categories, *forNew, *checked;
    brls::View* numbers;
};
