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

    std::string query;
    std::vector<int64_t> ids;
    List* list;
    Switcher* place;
};
