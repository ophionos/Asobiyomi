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

// The library's manga of one source. A looks for the chosen one in the other sources.
class MoveListScreen : public Screen
{
  public:
    explicit MoveListScreen(const Json& source);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load();

    Json source;
    Json manga      = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};
