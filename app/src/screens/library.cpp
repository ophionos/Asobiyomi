#include "library.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/update_line.hpp"
#include "../ui/views.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "stores.hpp"

using namespace brls::literals;

static const std::vector<std::string> SORTS = { "title", "added", "read", "unread" };
// The core's names for what the library can be narrowed down to.
static const std::vector<std::string> FILTERS = { "downloaded", "unread", "started", "bookmarked", "completed" };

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
    const Json on = settings::get("library_only", Json::array());
    for (const std::string& name : FILTERS)
        only.push_back(std::find(on.begin(), on.end(), name) != on.end());
    refresh();
}

void LibraryTab::refresh()
{
    const std::string by = settings::get("library_sort", "title");
    const bool down      = settings::get("library_down", false);
    requests.cancelAll();
    list->reshape(views::saved(views::LIBRARY)); // the settings may have been reset
    std::string filters;
    for (size_t i = 0; i < FILTERS.size(); i++)
        if (only[i])
            filters += (filters.empty() ? "" : ", ") + brls::getStr("library/only_" + FILTERS[i]);
    shownOnly->setText(brls::getStr("library/shown_only", filters));
    shownOnly->setVisibility(filters.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
    Json request = { { "request", "library" }, { "sort", by }, { "down", down }, { "query", query } };
    for (size_t i = 0; i < FILTERS.size(); i++)
        if (only[i])
            request[FILTERS[i]] = true;
    requests.send(request, [this](const Json& event) { show(event); });
}

void LibraryTab::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("library", event, [this] { refresh(); });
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
    if (query.empty() && std::find(only.begin(), only.end(), true) != only.end())
        return place->status()->message("library/none_fit"_i18n, "", "library/show_all"_i18n, [this] {
            only.assign(only.size(), false);
            settings::set("library_only", Json::array());
            refresh();
        });
    if (!query.empty())
    {
        place->status()->message(brls::getStr("library/nothing_found", query), "", "library/show_all"_i18n, [this] {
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
    };
    popups::menu("library/more"_i18n, choices);
}

void LibraryTab::filter()
{
    std::vector<std::string> labels;
    for (const std::string& name : FILTERS)
        labels.push_back(brls::getStr("library/only_" + name));
    popups::chooseMany("library/filter"_i18n, labels, only, [this](std::vector<bool> chosen) {
        only       = chosen;
        Json names = Json::array();
        for (size_t i = 0; i < only.size(); i++)
            if (only[i])
                names.push_back(FILTERS[i]);
        settings::set("library_only", names);
        refresh();
    });
}

void LibraryTab::search()
{
    popups::keyboard("library/search"_i18n, query, [this](const std::string& text) {
        query = text;
        refresh();
    });
}
