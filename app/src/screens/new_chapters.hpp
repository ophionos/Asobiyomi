#pragma once

#include "screen.hpp"

// New chapters of the manga in the library.
class NewTab : public Tab
{
  public:
    NewTab();
    void refresh() override;

  private:
    // One for each item of the list. A heading has no manga.
    struct Entry
    {
        int64_t manga = 0, chapter = 0, at = 0;
        bool read = false;
        std::string name, download;
    };

    void load();
    void show(const Json& event);
    void menu();
    void failures();

    std::vector<Entry> entries;
    int64_t day  = 0;
    bool more    = false;
    bool loading = false;
    List* list;
    Switcher* place;
};
