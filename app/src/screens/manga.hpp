#pragma once

#include <optional>
#include <set>

#include "../ui/picture.hpp"
#include "screen.hpp"

// A manga: its details on the left, its chapters on the right.
class MangaScreen : public Screen
{
  public:
    explicit MangaScreen(int64_t id);
    brls::View* content() override;
    void onContentAvailable() override;
    void onResume() override;

  private:
    // Shows what is stored; then asks the source if that isn't complete, or if the user wants it.
    void load(bool refresh);
    void ask();
    // Takes a part of the chapters. True once everything is there: then `show` it.
    bool complete(const Json& event);
    void show(const Json& event);
    void showChapters();
    void favorite();
    void choosePerson();
    void chooseGenre();
    void searchSource(const std::string& text, bool genre);
    void read();
    void markMenu();
    void mark(const std::vector<int64_t>& chapters, bool on);
    void menu();
    void move();
    void downloadMenu();
    // The reader's own files, which are never downloaded.
    bool isLocal() const { return manga["source"] == 0; }
    // The names of files that can't be opened, a line each.
    bool onlyDownloaded() const;
    std::string unreadable() const;
    void forAll();
    // How the chapters on this screen stand with the downloads.
    void downloads(const Json& event);
    // Choosing several chapters, with the buttons of the library: A picks one, X all, - turns it around, Y does something with them, B ends it.
    void choose(bool on);
    void pick(size_t index);
    // `around`: those that aren't, instead of those that are.
    void pickAll(bool around);
    void showFrom(size_t index); // this chapter and all below
    void sayChosen();
    void chosenMenu();
    void sayButtons();
    // A request that changes chapters, and then what is stored of them.
    void change(Json request);
    // The list has rows between the chapters where some are missing.
    std::optional<size_t> current() const;
    void showChapter(size_t index);
    Item itemOf(const Json& chapter) const;
    void setFlags(int64_t clear, int64_t set);
    // A request that changes which chapters are shown, and answers with them.
    void showWith(Json request);
    void chooseGroups();
    void writeNotes();
    // The oldest chapter on top, or the newest again.
    void turnOrder();

    int64_t id;
    Json manga;
    Json chapters = Json::array(); // of an answer that isn't complete
    // The rows of the list. They are made with each part of an answer: all at once would hold up a frame.
    struct Rows
    {
        std::vector<Item> items;
        std::vector<size_t> rowOf;     // for each chapter
        std::vector<size_t> chapterOf; // for each row
    };
    Rows coming; // of an answer that isn't complete
    Rows rows;   // those in the list, which has their items
    std::set<int64_t> chosen;
    bool choosing = false;
    Json fetching; // what the core said last about the downloads
    core::News news;
    bool asked   = false;
    bool asking  = false;
    bool placed  = false;
    bool turning = false; // the other order was asked for, and isn't there yet
    Picture* cover         = nullptr;
    brls::Label* name      = nullptr;
    brls::Label* people    = nullptr;
    brls::Label* facts     = nullptr;
    brls::Label* expected  = nullptr;
    brls::Label* genres    = nullptr;
    brls::Label* notes     = nullptr;
    brls::Label* about     = nullptr;
    brls::Box* above       = nullptr; // the line over the chapters: how many, and their order
    brls::Label* count     = nullptr;
    brls::Label* order     = nullptr;
    brls::Label* upcoming  = nullptr;
    brls::Button* next     = nullptr;
    brls::Button* keep     = nullptr;
    List* list             = nullptr;
    Switcher* place        = nullptr;
};
