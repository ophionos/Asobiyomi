#pragma once

#include "screen.hpp"

// The settings: a short list of sections. Each opens a page.
class SettingsTab : public Tab
{
  public:
    SettingsTab();
};

class SettingsPage : public Screen
{
  public:
    enum Section
    {
        Appearance,
        Reader,
        Library,
        Downloads,
        Sources,
        Tracking, // AccountsScreen
        Backups,
        Privacy,
        Network,
        About,
        Developer
    };

    explicit SettingsPage(Section section);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    void appearance();
    void reader();
    void library();
    void downloads();
    void sources();
    void backups();
    void privacy();
    void network();
    void about();
    void developer();

    void space();
    void sayAgent(const Json& event);
    void chooseAgent();
    // The rows about categories. All but the first are there only if there are any.
    void sortCategories();
    void chooseForNew();
    void chooseSpared();
    brls::View* whenToCheck();
    void saySkipped();
    void chooseSkipped();
    // Categories to include or leave out, for one of the two settings that need them.
    void chooseWhich(const std::string& title, const std::string& key);
    brls::View* lookCell();

    Section section;
    brls::Box* box = nullptr;
    Json all       = Json::array(); // the categories
    // Each is only on its own page.
    brls::DetailCell *used = nullptr, *fetchedSize = nullptr, *skipped = nullptr, *agent = nullptr;
    brls::DetailCell *categories = nullptr, *forNew = nullptr, *checked = nullptr, *fetched = nullptr, *spared = nullptr;
    std::string agentText;
    bool ownAgent = false;
    brls::View* numbers      = nullptr;
    brls::View* orders       = nullptr;
    brls::Label* lastBackup = nullptr;
};
