#pragma once

#include "screen.hpp"

// The sources of the library's manga, also those whose extension is gone.
class MoveSourcesScreen : public Screen
{
  public:
    MoveSourcesScreen();
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load();

    Json sources    = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};

// The library's manga of one source. A looks for the chosen one in the other sources, X for all of them at once, and Y picks several first.
class MoveListScreen : public Screen
{
  public:
    explicit MoveListScreen(const Json& source);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load();
    void choose(bool on);
    void pick(size_t index);
    // `around`: those that aren't, instead of those that are.
    void pickAll(bool around);
    void sayTitle();
    // All, or those that were picked.
    void find();

    Json source;
    Json manga = Json::array();
    std::vector<Item> items; // as the list has them
    bool choosing = false;
    std::vector<brls::ActionIdentifier> whileChoosing;
    List* list      = nullptr;
    Switcher* place = nullptr;
};
