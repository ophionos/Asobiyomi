#include "browse.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "source.hpp"

using namespace brls::literals;

static constexpr size_t RESULTS = 4;

BrowseTab::BrowseTab()
{
    list = new List(List::RowsWithIcons);
    list->onSelect = [this](size_t index) {
        settings::set("last_source", sources[index]["id"]);
        Screen::open(new SourceScreen(sources[index]));
    };
    place = new Switcher(list);
    addView(place);
    button("browse/search_all"_i18n, brls::BUTTON_X, [this] { searchAll(); });
    button("browse/pin"_i18n, brls::BUTTON_Y, [this] { pin(); });
    button("browse/languages"_i18n, brls::BUTTON_BACK, [this] { chooseLanguages(requests, [this] { refresh(); }); });
    refresh();
}

void BrowseTab::refresh()
{
    requests.send({ { "request", "sources" } }, [this](const Json& event) { show(event); });
}

void BrowseTab::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("browse", event, [this] { refresh(); });
    sources = Json::array();
    std::vector<Item> items;
    const auto heading = [&](const std::string& text) {
        Item item { text };
        item.heading = true;
        items.push_back(item);
        sources.push_back(nullptr);
    };
    const auto add = [&](const Json& source, bool withLanguage) {
        sources.push_back(source);
        Item item { source["name"] };
        if (withLanguage)
            item.subtitle = words::language(source["language"]);
        item.detail  = source.value("adult", false) ? "browse/adult"_i18n : "";
        item.picture = images::icon(source["package"]);
        items.push_back(item);
    };
    // Those pinned stand above the rest, and only there. The one used last is found again quickly, and keeps its own place.
    const Json pinned = settings::get("pinned_sources", Json::array());
    const Json last   = settings::get("last_source", nullptr);
    const auto isPinned = [&](const Json& source) { return std::find(pinned.begin(), pinned.end(), source["id"]) != pinned.end(); };
    std::vector<Json> top, rest;
    for (const Json& source : event["sources"])
        if (settings::showsLanguage(source["language"]))
            (isPinned(source) ? top : rest).push_back(source);
    if (!top.empty())
        heading("browse/pinned"_i18n);
    for (const Json& source : top)
        add(source, true);
    const auto used = std::find_if(rest.begin(), rest.end(), [&](const Json& source) { return source["id"] == last; });
    if (used != rest.end())
    {
        heading("browse/last"_i18n);
        add(*used, true);
    }
    std::string language;
    for (const Json& source : rest)
    {
        if (source["language"] != language)
        {
            language = source["language"];
            heading(words::language(language));
        }
        add(source, false);
    }
    core::log("screen browse: " + std::to_string(items.size()));
    if (!items.empty())
    {
        list->set(std::move(items), true);
        return place->showContent();
    }
    if (event["sources"].empty())
        place->status()->message("browse/empty"_i18n, "browse/empty_hint"_i18n, "library/to_extensions"_i18n,
            [] { MainScreen::go(MainScreen::Extensions); });
    else
        place->status()->message("browse/other_languages"_i18n, "", "browse/languages"_i18n,
            [this] { chooseLanguages(requests, [this] { refresh(); }); });
}

void BrowseTab::pin()
{
    const auto index = list->current();
    if (!index || !sources[*index].is_object())
        return;
    const Json id = sources[*index]["id"];
    Json pinned   = settings::get("pinned_sources", Json::array());
    const auto at = std::find(pinned.begin(), pinned.end(), id);
    if (at == pinned.end())
        pinned.push_back(id);
    else
        pinned.erase(at);
    settings::set("pinned_sources", pinned);
    refresh();
}

void BrowseTab::searchAll()
{
    Json all = Json::array();
    for (const Json& source : sources)
        // The one used last is there twice.
        if (source.is_object() && std::find(all.begin(), all.end(), source) == all.end())
            all.push_back(source);
    if (all.empty())
        return;
    popups::keyboard("browse/search_all"_i18n, "", [all](const std::string& text) {
        if (!text.empty())
            Screen::open(new SearchAllScreen(text, all));
    });
}

void searchEverywhere(core::Requests& requests, const std::string& text)
{
    requests.send({ { "request", "sources" } }, [text](const Json& event) {
        if (failed(event))
            return complain(event);
        Json shown = Json::array();
        for (const Json& source : event["sources"])
            if (settings::showsLanguage(source["language"]))
                shown.push_back(source);
        shown.empty() ? popups::message("browse/empty"_i18n) : Screen::open(new SearchAllScreen(text, shown));
    });
}

SearchAllScreen::SearchAllScreen(const std::string& query, const Json& sources)
    : Screen(brls::getStr("browse/results", query))
    , query(query)
{
    for (const Json& source : sources)
        parts.push_back({ source, "browse/searching"_i18n, {}, {} });
}

brls::View* SearchAllScreen::content()
{
    list = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) {
        const Place place = places[index];
        if (place.manga)
            Screen::open(new MangaScreen(place.manga));
        else
            Screen::open(new SourceScreen(parts[place.part].source, query));
    };
    return list;
}

void SearchAllScreen::onContentAvailable()
{
    rebuild();
    for (size_t i = 0; i < parts.size(); i++)
    {
        const Json request = { { "request", "browse" }, { "source", parts[i].source["id"] }, { "list", "search" }, { "query", query } };
        requests.send(request, [this, i](const Json& event) {
            Part& part = parts[i];
            if (failed(event))
            {
                part.note = words::problem(event).title;
                return rebuild();
            }
            const Json& found = event["manga"];
            part.note         = found.empty() ? "browse/no_results"_i18n : words::amount("browse/found", found.size());
            for (const Json& manga : found)
            {
                if (part.items.size() == RESULTS)
                    break;
                part.ids.push_back(manga["id"]);
                Item item { manga["title"] };
                item.detail  = manga.value("favorite", false) ? "source/in_library"_i18n : "";
                item.picture = images::cover(part.ids.back());
                part.items.push_back(item);
            }
            core::log("screen search: " + part.source["name"].get<std::string>() + ": " + std::to_string(found.size()));
            rebuild();
        });
    }
}

// A source's own row leads to all its results.
void SearchAllScreen::rebuild()
{
    // Also when another screen lies over this one.
    const size_t before = list->focusIndex();
    const Place focus   = before < places.size() ? places[before] : Place { 0, 0 };
    places.clear();
    std::vector<Item> items;
    size_t at = 0;
    for (size_t i = 0; i < parts.size(); i++)
    {
        if (focus.part == i && focus.manga == 0)
            at = items.size();
        Item own { parts[i].source["name"] };
        own.subtitle = words::language(parts[i].source["language"]);
        own.detail   = parts[i].note;
        own.picture  = images::icon(parts[i].source["package"]);
        items.push_back(own);
        places.push_back({ i, 0 });
        for (size_t k = 0; k < parts[i].items.size(); k++)
        {
            if (focus.part == i && focus.manga == parts[i].ids[k])
                at = items.size();
            items.push_back(parts[i].items[k]);
            places.push_back({ i, parts[i].ids[k] });
        }
    }
    list->set(std::move(items));
    list->focusOn(at);
}
