#pragma once

#include "../ui/moving.hpp"
#include "screen.hpp"

class BrowseTab : public Tab
{
  public:
    BrowseTab();
    void refresh() override;

  private:
    void show(const Json& event);
    void searchAll();
    void pin();
    void menu();
    void chooseSources();

    Json sources = Json::array(); // one for each item of the list; a heading has null
    Json all     = Json::array(); // in the chosen languages, also those that are hidden
    List* list;
    Switcher* place;
};

// The sources that the user wants to see, those that are pinned first.
void askForSources(core::Requests& requests, std::function<void(Json)> then);
bool isPinned(const Json& source);

// Asks for `text` in every source whose language is shown. With a plan, what is chosen there is where a manga moves to.
void searchEverywhere(core::Requests& requests, const std::string& text, const moving::Plans& plan = nullptr);

// Several results of each source, under its name.
class SearchAllScreen : public Screen
{
  public:
    SearchAllScreen(const std::string& query, const Json& sources, const moving::Plans& plan = nullptr);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    struct Part
    {
        Json source;
        std::string note; // instead of results
        std::vector<Item> items;
        std::vector<int64_t> ids;
        bool ended = false; // with results or without
    };
    struct Place
    {
        size_t part;
        int64_t manga; // 0 for the source's own row
    };
    // Asks the sources: all, or those that are pinned.
    void start();
    void rebuild();
    void menu();
    // Also the sources without a result.
    void showAll(bool on);
    void mark(int64_t id, bool favorite);
    bool somePinned() const;

    std::string query;
    Json sources;
    moving::Plans plan;
    std::vector<Part> parts;
    std::vector<Place> places;
    List* list      = nullptr;
    Switcher* place = nullptr;
};
