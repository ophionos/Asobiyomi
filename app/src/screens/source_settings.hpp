#pragma once

#include "screen.hpp"

// What an extension lets the user change about a source.
class SourceSettingsScreen : public Screen
{
  public:
    explicit SourceSettingsScreen(const Json& source);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void load();
    void show(const Json& preferences);
    void set(const std::string& key, const Json& value);

    Json source;
    Json waiting; // preferences to show when nothing lies over the screen any more
    brls::Box* box  = nullptr;
    Switcher* place = nullptr;
};
