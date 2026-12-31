#pragma once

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

    Json sources = Json::array(); // one for each item of the list; a heading has null
    List* list;
    Switcher* place;
};

// Asks for `text` in every source whose language is shown.
void searchEverywhere(core::Requests& requests, const std::string& text);

// Several results of each source, under its name.
class SearchAllScreen : public Screen
{
  public:
    SearchAllScreen(const std::string& query, const Json& sources);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    struct Part
    {
        Json source;
        std::string note; // instead of results
        std::vector<Item> items;
        std::vector<int64_t> ids;
    };
    struct Place
    {
        size_t part;
        int64_t manga; // 0 for the source's own row
    };
    void rebuild();

    std::string query;
    std::vector<Part> parts;
    std::vector<Place> places;
    List* list = nullptr;
};
