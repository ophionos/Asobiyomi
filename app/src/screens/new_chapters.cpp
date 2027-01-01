#include "new_chapters.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/update_line.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "upcoming.hpp"
#include "reader.hpp"

using namespace brls::literals;

// The core's names for what the list can be narrowed down to.
static const std::vector<std::string> FILTERS = { "downloaded", "unread", "started", "bookmarked" };
// Someone who only walks past this tab hasn't seen what is on it.
static constexpr int SEEN_AFTER = 1500;

NewTab::NewTab()
{
    list = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) { openReader(entries[index].chapter); };
    list->onEnd    = [this] {
        if (more && !loading)
            load();
    };
    place = new Switcher(list);
    addView(new UpdateLine());
    addView(shownOnly = new brls::Label());
    shownOnly->setFontSize(18);
    shownOnly->setMargins(14, 24, 4, 44);
    shownOnly->setTextColor(brls::Application::getTheme()["brls/accent"]);
    addView(place);
    button("new/update"_i18n, brls::BUTTON_X, [this] { updateLibrary(requests); });
    button("history/details"_i18n, brls::BUTTON_Y, [this] {
        if (const auto index = list->current())
            Screen::open(new MangaScreen(entries[*index].manga));
    });
    button("library/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    refresh();
}

void NewTab::refresh()
{
    requests.cancelAll();
    entries.clear();
    day = 0;
    only.clear();
    std::string filters;
    const Json on = settings::get("new_only", Json::array());
    for (const std::string& name : FILTERS)
        if (std::find(on.begin(), on.end(), name) != on.end())
        {
            only.push_back(name);
            filters += (filters.empty() ? "" : ", ") + brls::getStr("library/only_" + name);
        }
    shownOnly->setText(brls::getStr("library/shown_only", filters));
    shownOnly->setVisibility(filters.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    load();
}

void NewTab::load()
{
    loading      = true;
    Json request = { { "request", "new_chapters" }, { "only", only } };
    if (!entries.empty())
        request["before"] = { { "at", entries.back().at }, { "chapter", entries.back().chapter } };
    requests.send(request, [this](const Json& event) { show(event); });
}

void NewTab::show(const Json& event)
{
    loading = false;
    if (failed(event))
        return place->status()->error("new chapters", event, [this] { refresh(); });
    const bool first = entries.empty();
    more             = event["more"];
    if (first)
        brls::delay(SEEN_AFTER, [this, alive = std::weak_ptr<bool>(alive), newest = event["newest"]] {
            if (!alive.expired())
                requests.send({ { "request", "new_seen" }, { "at", newest } }, [](const Json&) { MainScreen::count(); });
        });
    std::vector<Item> items;
    for (const Json& found : event["new_chapters"])
    {
        const int64_t at = found["at"];
        if (words::dayNumber(at) != day)
        {
            day = words::dayNumber(at);
            Item heading { words::day(at) };
            heading.heading = true;
            items.push_back(heading);
            entries.push_back({});
        }
        const std::string download = found["download"].is_string() ? found["download"] : "";
        entries.push_back({ found["manga"], found["chapter"], at, found["read"], found["name"], download });
        Item item { found["title"] };
        const std::string name = found["name"], group = found["scanlators"];
        item.subtitle = group.empty() ? name : brls::getStr("manga/chapter_facts", name, group);
        item.dim      = found["read"];
        item.detail   = item.dim ? "manga/read"_i18n : "";
        item.mark     = words::downloadMark(download);
        item.picture  = images::cover(found["manga"]);
        items.push_back(item);
    }
    core::log("screen new chapters: " + std::to_string(entries.size()));
    if (entries.empty())
    {
        list->set({});
        if (!only.empty())
            return place->status()->message("new/none_fit"_i18n, "", "library/show_all"_i18n, [this] {
                settings::set("new_only", Json::array());
                refresh();
            });
        return place->status()->message("new/empty"_i18n, "new/empty_hint"_i18n, "new/update"_i18n, [this] { updateLibrary(requests); });
    }
    if (first)
        list->set(std::move(items), true);
    else
        list->add(std::move(items));
    place->showContent();
}

void NewTab::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    const auto after = [this](const Json& event) {
        complain(event);
        refresh();
    };
    if (const auto index = list->current())
    {
        const Entry entry = entries[*index];
        choices.push_back({ entry.read ? "manga/mark_unread"_i18n : "manga/mark_read"_i18n, [this, entry, after] {
                               requests.send({ { "request", "read" }, { "chapters", { entry.chapter } }, { "on", !entry.read } }, after);
                           } });
        if (entry.download.empty())
            choices.push_back({ "downloads/download"_i18n,
                [this, entry, after] { requests.send({ { "request", "download" }, { "chapters", { entry.chapter } } }, after); } });
    }
    choices.push_back({ "library/filter"_i18n, [this] { filter(); } });
    choices.push_back({ "new/failures"_i18n, [this] { failures(); } });
    if (!entries.empty())
        choices.push_back({ "new/clear"_i18n, [this, after] {
                               popups::ask("new/clear_question"_i18n, "new/clear"_i18n,
                                   [this, after] { requests.send({ { "request", "forget_new" } }, after); });
                           } });
    choices.push_back({ "new/upcoming"_i18n, [] { Screen::open(new UpcomingScreen()); } });
    popups::menu("library/more"_i18n, choices);
}

void NewTab::filter()
{
    std::vector<std::string> labels;
    std::vector<bool> on;
    for (const std::string& name : FILTERS)
    {
        labels.push_back(brls::getStr("library/only_" + name));
        on.push_back(std::find(only.begin(), only.end(), name) != only.end());
    }
    popups::chooseMany("library/filter"_i18n, labels, on, [this](std::vector<bool> chosen) {
        Json names = Json::array();
        for (size_t i = 0; i < chosen.size(); i++)
            if (chosen[i])
                names.push_back(FILTERS[i]);
        settings::set("new_only", names);
        refresh();
    });
}

// Which manga could not be asked for, each with the reason.
class FailuresScreen : public Screen
{
  public:
    explicit FailuresScreen(Json failures)
        : Screen("new/failures"_i18n)
        , failures(std::move(failures))
    {
    }
    brls::View* content() override
    {
        auto* list = new List(List::RowsWithCovers);
        std::vector<Item> items;
        for (const Json& one : failures)
        {
            const words::Problem why = words::problem(one);
            Item item { one["title"] };
            item.subtitle = why.detail.empty() ? why.title : why.title + " " + why.detail;
            item.picture  = images::cover(one["manga"]);
            items.push_back(item);
        }
        core::log("screen failures: " + std::to_string(items.size()));
        list->set(std::move(items));
        list->onSelect = [this](size_t index) { Screen::open(new MangaScreen(failures[index]["manga"])); };
        return list;
    }

  private:
    Json failures;
};

void NewTab::failures()
{
    requests.send({ { "request", "update" } }, [](const Json& event) {
        if (failed(event) || event["failures"].empty())
            return popups::message("new/no_failures"_i18n);
        Screen::open(new FailuresScreen(event["failures"]));
    });
}
