#include "library.hpp"

#include "../images.hpp"
#include "../settings.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "stores.hpp"

using namespace brls::literals;

static const std::vector<std::string> SORTS = { "title", "added", "read", "unread" };

LibraryTab::LibraryTab()
{
    list = new List(List::Covers);
    list->onSelect = [this](size_t index) { Screen::open(new MangaScreen(ids[index])); };
    place = new Switcher(list);
    addView(place);
    button("library/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("library/sort"_i18n, brls::BUTTON_Y, [this] { sort(); });
    refresh();
}

void LibraryTab::refresh()
{
    const std::string by = settings::get("library_sort", "title");
    const bool down      = settings::get("library_down", false);
    requests.cancelAll();
    requests.send({ { "request", "library" }, { "sort", by }, { "down", down }, { "query", query } },
        [this](const Json& event) { show(event); });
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
        items.push_back(item);
    }
    core::log("screen library: " + std::to_string(now.size()));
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

void LibraryTab::search()
{
    popups::keyboard("library/search"_i18n, query, [this](const std::string& text) {
        query = text;
        refresh();
    });
}
