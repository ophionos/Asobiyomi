#pragma once

#include <set>

#include "screen.hpp"

// One source: what is popular, what is new, and a search.
class SourceScreen : public Screen
{
  public:
    // As in the answer to the request `sources`. With a query it starts with a search.
    explicit SourceScreen(const Json& source, const std::string& query = "");
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    enum Mode
    {
        Popular,
        Latest,
        Search
    };
    void start(Mode mode);
    void step(int by);
    void load();
    void show(const Json& event);
    void search();
    void filter();
    void menu();
    void makeTabs();
    void markTabs();
    std::string nameOf(Mode which) const;
    std::vector<Item> itemsFrom(size_t first) const;

    Json source;
    std::string query;
    Json filters = Json::array(); // as changed by the user
    Mode mode;
    int page     = 0;
    bool more    = false;
    bool loading = false;
    bool asked   = false; // for the filters
    std::vector<int64_t> ids;
    std::vector<std::string> titles;
    std::set<int64_t> favorites;
    uint64_t running = 0;
    List* list       = nullptr;
    Switcher* place  = nullptr;
    std::vector<brls::Button*> tabs;
    brls::Button* rest = nullptr; // "…", when the tabs don't fit beside the name
    bool folded        = false;
};

// Lets the user choose which languages are shown. In Browse and Extensions.
void chooseLanguages(core::Requests& requests, std::function<void()> done);
