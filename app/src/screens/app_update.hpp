// Looks for a newer version of the app, and fetches it.
#pragma once

#include "screen.hpp"

class AppUpdateScreen : public Screen
{
  public:
    AppUpdateScreen();
    void onContentAvailable() override;

  protected:
    brls::View* content() override;

  private:
    void look();
    void offer(const Json& event);
    void fetch();
    void ready(const std::string& version);

    std::string version;
    std::string progress;
    brls::Box* box;
    Switcher* place;
};
