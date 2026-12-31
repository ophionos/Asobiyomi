#pragma once

#include <unordered_map>
#include <unordered_set>

#include "../ui/moving.hpp"
#include "screen.hpp"

// One source: what is popular, what is new, and a search.
class SourceScreen : public Screen
{
  public:
    // As in the answer to the request `sources`. With a query it starts with a search. A genre is looked for in the source's filters first.
    // With a plan, what is chosen is where a manga moves to.
    explicit SourceScreen(const Json& source, const std::string& query = "", bool genre = false, const moving::Plans& plan = nullptr);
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
    // `fresh`: from the site, not what the core kept of it.
    void start(Mode mode, bool fresh = false);
    void step(int by);
    void load(bool fresh = false);
    void show(const Json& event);
    void offerLogin(const Json& event);
    void search();
    void filter();
    void startGenre();
    void keep(size_t index);
    void menu();
    void makeTabs();
    void markTabs();
    std::string nameOf(Mode which) const;
    Item item(size_t index) const;

    Json source;
    std::string query;
    moving::Plans plan;
    std::string byGenre; // the genre that the filters stand for, if they came from a manga's page
    Json filters = Json::array(); // as changed by the user
    Mode mode;
    int page     = 0;
    bool more    = false;
    bool loading = false;
    bool asked   = false; // for the filters
    bool genre;           // `query` is one, and the filters weren't asked for it yet
    std::vector<int64_t> ids;
    size_t shown  = 0; // how many were in the list when the page was asked for
    size_t before = 0; // how many were seen when the page was asked for
    std::vector<std::string> titles;
    std::unordered_map<int64_t, size_t> places; // of each manga in `ids`
    std::unordered_set<int64_t> favorites;
    std::unordered_set<int64_t> seen; // all that the site named, also those that are hidden
    uint64_t running = 0;
    List* list       = nullptr;
    Switcher* place  = nullptr;
    std::vector<brls::Button*> tabs;
    brls::Button* rest = nullptr; // "…", when the tabs don't fit beside the name
    bool folded        = false;
};

// Lets the user choose which languages are shown. In Browse and Extensions.
void chooseLanguages(core::Requests& requests, std::function<void()> done);
