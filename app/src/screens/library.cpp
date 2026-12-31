#include "library.hpp"

#include <algorithm>
#include <chrono>
#include <random>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/update_line.hpp"
#include "../ui/views.hpp"
#include "browse.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "stores.hpp"

using namespace brls::literals;

static const std::vector<std::string> SORTS = { "title", "added", "read", "unread", "latest", "found", "chapters", "random" };
// The core's names for what the library can be narrowed down to.
static const std::vector<std::string> FILTERS = { "downloaded", "unread", "started", "bookmarked", "completed" };
// What the user wants to see of them, in two lists: the first is older than the second.
static constexpr const char *ONLY = "library_only", *NOT = "library_not";
// Marks on the covers. Each is a setting, off at first.
static const std::vector<std::string> MARKS = { "library_mark_downloads", "library_mark_language" };

static int64_t now()
{
    return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch()).count();
}

LibraryTab::LibraryTab()
{
    list = new List(views::saved(views::LIBRARY));
    list->onSelect = [this](size_t index) { Screen::open(new MangaScreen(ids[index])); };
    place = new Switcher(list);
    addView(new UpdateLine());
    // Or someone wonders where the others are.
    addView(shownOnly = new brls::Label());
    shownOnly->setFontSize(18);
    shownOnly->setMargins(14, 24, 4, 44);
    shownOnly->setTextColor(brls::Application::getTheme()["brls/accent"]);
    addView(place);
    button("library/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("library/sort"_i18n, brls::BUTTON_Y, [this] { sort(); });
    button("library/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    const Json only = settings::get(ONLY, Json::array()), without = settings::get(NOT, Json::array());
    const auto has = [](const Json& list, const std::string& name) { return std::find(list.begin(), list.end(), name) != list.end(); };
    for (const std::string& name : FILTERS)
        filters.push_back(has(only, name) ? 1 : has(without, name) ? 2 : 0);
    refresh();
}

void LibraryTab::refresh()
{
    const std::string by = settings::get("library_sort", "title");
    const bool down      = settings::get("library_down", false);
    requests.cancelAll();
    list->reshape(views::saved(views::LIBRARY)); // the settings may have been reset
    std::string words;
    for (size_t i = 0; i < FILTERS.size(); i++)
        if (filters[i])
            words += (words.empty() ? "" : ", ") + brls::getStr((filters[i] == 1 ? "library/only_" : "library/not_") + FILTERS[i]);
    shownOnly->setText(brls::getStr("library/shown_only", words));
    shownOnly->setVisibility(words.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    Json request = { { "request", "library" }, { "sort", by }, { "down", down }, { "query", query }, { "seed", settings::get("library_seed", 0) } };
    for (size_t i = 0; i < FILTERS.size(); i++)
        if (filters[i])
            request[FILTERS[i]] = filters[i] == 1;
    requests.send(request, [this](const Json& event) { show(event); });
}

// A code is short enough for a cover: "EN", "PT-BR".
static std::string shortLanguage(std::string code)
{
    if (code == "all")
        return "library/many_languages"_i18n;
    std::transform(code.begin(), code.end(), code.begin(), [](unsigned char c) { return std::toupper(c); });
    return code;
}

void LibraryTab::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("library", event, [this] { refresh(); });
    const bool downloads = settings::get(MARKS[0], false), language = settings::get(MARKS[1], false);
    std::vector<int64_t> now;
    std::vector<Item> items;
    for (const Json& manga : event["library"])
    {
        now.push_back(manga["id"]);
        Item item { manga["title"] };
        item.picture = images::cover(now.back());
        item.badge   = manga["unread"];
        if (manga["last_read"].is_string())
            item.subtitle = brls::getStr("library/last_read", manga["last_read"].get<std::string>());
        else if (!manga["started"].get<bool>())
            item.subtitle = "library/not_started"_i18n;
        if (downloads && manga["downloaded"] != 0)
            item.detail = words::downloadMark("there") + std::to_string(manga["downloaded"].get<int>());
        if (language && manga["language"].is_string())
            item.detail += (item.detail.empty() ? "" : "  ") + shortLanguage(manga["language"]);
        items.push_back(item);
    }
    core::log("screen library: " + std::to_string(now.size()) + ", " + views::name(views::LIBRARY));
    const bool same = now == ids;
    ids             = std::move(now);
    if (ids.empty())
        return empty();
    if (same)
        list->change(std::move(items));
    else
        list->set(std::move(items), true);
    place->showContent();
}

void LibraryTab::empty()
{
    list->set({});
    if (query.empty() && filters != std::vector<int>(filters.size()))
        return place->status()->message("library/none_fit"_i18n, "", "library/show_all"_i18n, [this] {
            filters.assign(filters.size(), 0);
            settings::set(ONLY, Json::array());
            settings::set(NOT, Json::array());
            refresh();
        });
    if (!query.empty())
    {
        place->status()->message(brls::getStr("library/nothing_found", query), "", "browse/search_all"_i18n,
            [this] { searchEverywhere(requests, query); });
        place->status()->also("library/show_all"_i18n, [this] {
            query.clear();
            refresh();
        });
        return;
    }
    // What to do next depends on how far the user is.
    requests.send({ { "request", "sources" } }, [this](const Json& event) {
        if (!failed(event) && !event["sources"].empty())
            return place->status()->message("library/empty"_i18n, "library/empty_hint"_i18n, "library/to_browse"_i18n,
                [] { MainScreen::go(MainScreen::Browse); });
        requests.send({ { "request", "stores" } }, [this](const Json& event) {
            if (!failed(event) && !event["stores"].empty())
                return place->status()->message("library/no_extensions"_i18n, "library/no_extensions_hint"_i18n,
                    "library/to_extensions"_i18n, [] { MainScreen::go(MainScreen::Extensions); });
            place->status()->message("library/welcome"_i18n, "library/welcome_hint"_i18n, "library/add_store"_i18n,
                [] { Screen::open(new StoresScreen()); });
        });
    });
}

void LibraryTab::sort()
{
    std::vector<popups::Choice> choices;
    int selected           = 0;
    const std::string by   = settings::get("library_sort", "title");
    const bool down        = settings::get("library_down", false);
    for (const std::string& sort : SORTS)
    {
        if (sort == by)
            selected = static_cast<int>(choices.size());
        choices.push_back({ brls::getStr("library/sort_" + sort), [this, sort] {
                               settings::set("library_sort", sort);
                               settings::set("library_down", false);
                               // Another order each time it is chosen, and the same one until then.
                               if (sort == "random")
                                   settings::set("library_seed", now());
                               refresh();
                           } });
    }
    choices.push_back({ "library/turn_around"_i18n, [this, down] {
                           settings::set("library_down", !down);
                           refresh();
                       } });
    popups::menu("library/sort"_i18n, choices, selected);
}

void LibraryTab::menu()
{
    std::vector<popups::Choice> choices = {
        { "library/update"_i18n, [this] { updateLibrary(requests); } },
        { "library/filter"_i18n, [this] { filter(); } },
        { "downloads/title"_i18n, [] { Screen::open(new DownloadsScreen()); } },
        { "views/title"_i18n, [this] { views::choose(views::LIBRARY, list); } },
        { "library/marks"_i18n, [this] { chooseMarks(); } },
    };
    if (!ids.empty())
        choices.push_back({ "library/any"_i18n, [this] { openAny(); } });
    popups::menu("library/more"_i18n, choices);
}

void LibraryTab::filter()
{
    std::vector<std::string> labels;
    for (const std::string& name : FILTERS)
        labels.push_back(brls::getStr("library/only_" + name));
    popups::chooseStates("library/filter"_i18n, labels, filters, [this](std::vector<int> chosen) {
        filters   = chosen;
        Json only = Json::array(), without = Json::array();
        for (size_t i = 0; i < filters.size(); i++)
            if (filters[i])
                (filters[i] == 1 ? only : without).push_back(FILTERS[i]);
        settings::set(ONLY, only);
        settings::set(NOT, without);
        refresh();
    });
}

void LibraryTab::chooseMarks()
{
    std::vector<bool> on;
    for (const std::string& mark : MARKS)
        on.push_back(settings::get(mark, false));
    popups::chooseMany("library/marks"_i18n, { "library/mark_downloads"_i18n, "library/mark_language"_i18n }, on, [this](std::vector<bool> chosen) {
        for (size_t i = 0; i < MARKS.size(); i++)
            settings::set(MARKS[i], chosen[i]);
        refresh();
    });
}

// One of those that are shown, so that the search and the filters count.
void LibraryTab::openAny()
{
    if (ids.empty())
        return;
    static std::minstd_rand chance(static_cast<unsigned>(now()));
    Screen::open(new MangaScreen(ids[std::uniform_int_distribution<size_t>(0, ids.size() - 1)(chance)]));
}

void LibraryTab::search()
{
    popups::keyboard("library/search"_i18n, query, [this](const std::string& text) {
        query = text;
        refresh();
    });
}
