#pragma once

#include "screen.hpp"

// The chapters that wait to be fetched, and those on the card.
class DownloadsScreen : public Screen
{
  public:
    DownloadsScreen();
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override { load(); }
    // The first entry of every menu "More": Downloads has no tab.
    static popups::Choice entry();

  private:
    void load();
    void show(const Json& event);
    void progress(const Json& now);
    void select(size_t index);
    void menu();
    void sort();
    // Sends a request whose answer matters only if it is an error. The core then says what is different.
    void ask(Json request);

    // What each row stands for. A heading is empty.
    std::vector<Json> rows;
    Json now;
    // Whose chapter comes next.
    int64_t first = 0;
    std::string room;
    brls::Label* state = nullptr;
    List* list         = nullptr;
    Switcher* place    = nullptr;
    core::News news;
};
