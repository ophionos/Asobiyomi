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
    // While something is fetched, the console must not fall asleep by itself. Each that fetches has a name. Its power button still works.
    static void stayAwake(const std::string& who, bool on);
    // Shows or hides the line that says that incognito mode is on.
    static void sayIncognito();
    // For the whole app. Without the line that says so, someone would think that their library is gone.
    static void showOnlyDownloaded(bool on);
    static void sayOnlyDownloaded();
    // Makes everything on this screen anew, in other colors. Only while no other screen lies over it.
    static void rebuild(Name tab);

  private:
    void takeB();
    void addTabs();
    brls::Box* line(const std::string& text);
    void hear();
    void showCount(Name tab, int count);

    bool coreRuns;
    std::function<void()> ready;
    core::Requests requests;
    brls::Box* place     = nullptr;
    brls::TabFrame* tabs = nullptr;
    StatusView* status   = nullptr;
    brls::Box* hidden    = nullptr; // the line for incognito mode
    brls::Box* narrowed  = nullptr; // the one for "downloaded only"
    Tab* tab             = nullptr;
    std::map<Name, brls::Label*> numbers;
    // What goes on behind the screens.
    std::unique_ptr<core::News> downloads, update;
    std::string stuck;
};
