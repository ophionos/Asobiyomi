#pragma once

#include "screen.hpp"

class LibraryTab : public Tab
{
  public:
    LibraryTab();
    void refresh() override;

  private:
    void show(const Json& event);
    void empty();
    void sort();
    void search();
    void menu();
    void filter();
    void chooseMarks();
    void openAny();

    std::string query;
    // For each of FILTERS: 0 both, 1 only these, 2 not these.
    std::vector<int> filters;
    brls::Label* shownOnly;
    std::vector<int64_t> ids;
    List* list;
    Switcher* place;
};
