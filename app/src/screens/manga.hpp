#pragma once

#include "../ui/picture.hpp"
#include "screen.hpp"

// A manga: its details on the left, its chapters on the right.
class MangaScreen : public Screen
{
  public:
    explicit MangaScreen(int64_t id);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    // Shows what is stored; then asks the source if that isn't complete, or if the user wants it.
    void load(bool refresh);
    void ask();
    // Takes a part of the chapters. True once everything is there: then `show` it.
    bool complete(const Json& event);
    void show(const Json& event);
    void showChapters();
    void favorite();
    void read();
    void markMenu();
    void mark(const std::vector<int64_t>& chapters, bool on);
    void menu();
    void setFlags(int64_t clear, int64_t set);

    int64_t id;
    Json manga;
    Json chapters = Json::array(); // of an answer that isn't complete
    std::vector<Item> items;       // and what the list shows of them
    bool asked   = false;
    bool asking  = false;
    bool placed  = false;
    Picture* cover         = nullptr;
    brls::Label* name      = nullptr;
    brls::Label* people    = nullptr;
    brls::Label* facts     = nullptr;
    brls::Label* genres    = nullptr;
    brls::Label* about     = nullptr;
    brls::Label* count     = nullptr;
    brls::Label* upcoming  = nullptr;
    brls::Button* next     = nullptr;
    brls::Button* keep     = nullptr;
    List* list             = nullptr;
    Switcher* place        = nullptr;
};
