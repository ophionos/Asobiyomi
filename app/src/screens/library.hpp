#pragma once

#include <set>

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
    void filter();
    void chooseMarks();
    void openAny();
    // Several manga: A picks them, and the other buttons do something else meanwhile.
    void choose(bool on);
    void pick(size_t index);
    void pickAll(bool around);
    void sayAbove();
    void chosenMenu();
    void downloadChosen();
    void removeChosen();
    void change(Json request, std::function<void(const Json&)> after = nullptr);

    std::string query;
    // For each of FILTERS: 0 both, 1 only these, 2 not these.
    std::vector<int> filters;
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
