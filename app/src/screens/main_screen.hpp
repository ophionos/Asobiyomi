// The first screen: the tabs.
#pragma once

#include "screen.hpp"

class MainScreen : public brls::Activity
{
  public:
    enum Name
    {
        Library,
        History,
        Browse,
        Extensions,
        Settings
    };

    // `ready` runs once, when the core has answered.
    MainScreen(bool coreRuns, std::function<void()> ready);
    ~MainScreen() override;
    brls::View* createContentView() override;
    void onContentAvailable() override;
    void onResume() override;

    // Goes to a tab from anywhere on this screen.
    static void go(Name tab);
    // What the open tab shows has changed.
    static void refreshTab();

  private:
    void addTabs();

    bool coreRuns;
    std::function<void()> ready;
    core::Requests requests;
    brls::Box* place     = nullptr;
    brls::TabFrame* tabs = nullptr;
    StatusView* status   = nullptr;
    Tab* tab             = nullptr;
};
