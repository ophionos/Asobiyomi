// The first screen: the tabs.
#pragma once

#include "screen.hpp"

class MainScreen : public brls::Activity
{
  public:
    enum Name
    {
        Library,
        New,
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
    // The numbers on the tabs may have changed.
    static void count();

  private:
    void addTabs();
    void hear();
    void showCount(Name tab, int count);

    bool coreRuns;
    std::function<void()> ready;
    core::Requests requests;
    brls::Box* place     = nullptr;
    brls::TabFrame* tabs = nullptr;
    StatusView* status   = nullptr;
    Tab* tab             = nullptr;
    std::map<Name, brls::Label*> numbers;
    // What goes on behind the screens.
    std::unique_ptr<core::News> downloads, update;
    std::string stuck;
};
