#pragma once

#include "screen.hpp"

class HistoryTab : public Tab
{
  public:
    HistoryTab();
    void refresh() override;

  private:
    // One for each item of the list. A heading has no manga.
    struct Entry
    {
        int64_t manga = 0, chapter = 0, at = 0;
    };

    void load();
    void show(const Json& event);
    void search();
    // A chapter, a manga, or all.
    void forget(Json what);
    void menu();

    std::vector<Entry> entries;
    std::string query;
    int64_t day  = 0;
    bool more    = false;
    bool loading = false;
    List* list;
    Switcher* place;
};
