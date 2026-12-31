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

    std::string query;
    // Which of FILTERS are on.
    std::vector<bool> only;
    brls::Label* shownOnly;
    std::vector<int64_t> ids;
    List* list;
    Switcher* place;
};
