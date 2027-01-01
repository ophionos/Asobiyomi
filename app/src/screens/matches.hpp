#pragma once

#include "../ui/moving.hpp"
#include "screen.hpp"

// A manga of the library that should move.
struct Leaving
{
    int64_t id;
    std::string title;
};

// Asks in which sources to look for them, then opens the screen below. `from`: the source that they all come from, or none.
void findMatches(core::Requests& requests, std::vector<Leaving> manga, const Json& from = Json::object());

// Many manga, each with the same one at another source as soon as it is found. Those with a tick move together.
class MatchesScreen : public Screen
{
  public:
    MatchesScreen(const std::vector<Leaving>& manga, const Json& sources);
    ~MatchesScreen() override;
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    struct Row
    {
        Leaving manga;
        Json match {};       // as in the event `progress` of crates/asobi-core/src/matching.rs
        int failed    = 0;     // sources that did not answer
        bool ended    = false; // with a match or without
        bool chosen   = false;
        bool stayed   = false; // it should have moved, and something went wrong
    };
    // Looks for those that nobody has looked for yet.
    void find();
    void take(const Json& event);
    Item item(const Row& row) const;
    void rebuild();
    void sayTitle();
    Row* current();
    void press(size_t index);
    void chooseAll(bool on);
    void searchByHand(Row& row);
    void menu();
    void ask();
    void move(bool both, bool downloads);

    std::vector<Row> rows;
    Json sources;
    bool moving     = false;
    List* list      = nullptr;
    Switcher* place = nullptr;
};
