#pragma once

#include "screen.hpp"

// The backups on the card, to make one or to choose one (docs/specs/backups.md).
class BackupsScreen : public Screen
{
  public:
    BackupsScreen();
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void make();

    Json backups    = Json::array();
    List* list      = nullptr;
    Switcher* place = nullptr;
};

// What is in one of them, and then what became of it.
class BackupScreen : public Screen
{
  public:
    BackupScreen(const std::string& title, std::string file);
    brls::View* content() override;
    void onContentAvailable() override;

  private:
    void load();
    void restore();
    void showRestored(const Json& event);

    std::string file;
    bool restorable = false;
    size_t missing  = 0; // the first row of the missing extensions
    List* list      = nullptr;
    Switcher* place = nullptr;
};
