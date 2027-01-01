#pragma once

#include <map>
#include <set>

#include "../ui/tab_row.hpp"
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
    void view();
    void update();
    void filter();
    struct Filter
    {
        std::string only, without;
    };
    std::vector<std::pair<std::string, Filter>> offered() const;
    int stateOf(const std::string& filter) const;
    bool filtered() const;
    void chooseMarks();
    void openAny();
    // Several manga: A picks them, and the other buttons do something else meanwhile.
    void choose(bool on);
    void pick(size_t index);
    void pickAll(bool around);
    void sayAbove();
    // The categories. Without any there is no row, and all manga are shown.
    void sayTabs();
    void open(size_t tab);
    void step(int by);
    void chosenMenu();
    void downloadChosen();
    void sortChosen();
    void moveChosen();
    void removeChosen();
    void change(Json request, std::function<void(const Json&)> after = nullptr);

    std::string query;
    // What of it a source can be asked for.
    std::string forSources;
    // Of the last answer: `id`, `name` and `count` of each, and which one is open.
    Json tabs     = Json::array();
    size_t tab    = 0;
    int64_t total = 0; // of the whole library
    std::string sortedBy = "title"; // what is shown
    bool sortedDown      = false;
    bool turned   = false; // to another category, whose manga aren't here yet
    TabRow* row;
    // By name: 1 only these, 2 not these. Without an entry both.
    std::map<std::string, int> filters;
    Json trackers = Json::array(); // where someone is logged in
    brls::Label* shownOnly;
    std::vector<int64_t> ids;
    std::vector<Item> items; // as the list has them
    std::set<int64_t> withDownloads;
    bool choosing = false;
    std::set<int64_t> chosen;
    std::vector<brls::ActionIdentifier> whileChoosing;
    // Apart from `requests`: a refresh must not cancel them.
    core::Requests changes;
    // For what runs in the next frame, when this may be gone.
    std::shared_ptr<bool> alive = std::make_shared<bool>(true);
    List* list;
    Switcher* place;
};
