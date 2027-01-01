#include "browse.hpp"

#include <algorithm>
#include <set>

#include "../images.hpp"
#include "../incognito.hpp"
#include "../settings.hpp"
#include "../ui/keeping.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "move.hpp"
#include "source.hpp"

using namespace brls::literals;

static constexpr size_t RESULTS = 4;

BrowseTab::BrowseTab()
{
    list = new List(List::RowsWithIcons);
    list->onSelect = [this](size_t index) {
        if (!incognito::on() && !incognito::of(sources[index].value("package", "")))
            settings::set("last_source", sources[index]["id"]);
        Screen::open(new SourceScreen(sources[index]));
    };
    place = new Switcher(list);
    addView(place);
    button("browse/search_all"_i18n, brls::BUTTON_X, [this] { searchAll(); });
    button("browse/pin"_i18n, brls::BUTTON_Y, [this] { pin(); });
    button("browse/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    refresh();
}

void BrowseTab::refresh()
{
    requests.send({ { "request", "sources" } }, [this](const Json& event) { show(event); });
}

static bool isIn(const Json& ids, const Json& source)
{
    return std::find(ids.begin(), ids.end(), source["id"]) != ids.end();
}

static bool isLeftOut(const Json& source)
{
    return isIn(settings::get("hidden_sources", Json::array()), source);
}

static bool isShown(const Json& source)
{
    return source.value("local", false) || settings::showsLanguage(source["language"]);
}

bool isPinned(const Json& source)
{
    return isIn(settings::get("pinned_sources", Json::array()), source);
}

static void leaveOut(const Json& source, bool on)
{
    Json hidden   = settings::get("hidden_sources", Json::array());
    const auto at = std::find(hidden.begin(), hidden.end(), source["id"]);
    if (on == (at != hidden.end()))
        return;
    on ? hidden.push_back(source["id"]) : void(hidden.erase(at));
    settings::set("hidden_sources", hidden);
}

void BrowseTab::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (const auto index = list->current(); index && sources[*index].is_object())
        choices.push_back({ brls::getStr("browse/hide", sources[*index]["name"].get<std::string>()), [this, source = sources[*index]] {
                               leaveOut(source, true);
                               popups::message(brls::getStr("browse/hidden", source["name"].get<std::string>()));
                               refresh();
                           } });
    if (!all.empty())
        choices.push_back({ "browse/choose_sources"_i18n, [this] { chooseSources(); } });
    choices.push_back({ "browse/languages"_i18n, [this] { chooseLanguages(requests, [this] { refresh(); }); } });
    choices.push_back({ "moving/several"_i18n, [] { Screen::open(new MoveSourcesScreen()); } });
    popups::menu("browse/more"_i18n, choices);
}

// All in the chosen languages, those that are hidden too.
void BrowseTab::chooseSources()
{
    std::vector<std::string> names;
    std::vector<bool> on;
    for (const Json& source : all)
    {
        const std::string name = source["name"];
        names.push_back(source.value("local", false) ? name : brls::getStr("extensions/source", name, words::language(source["language"])));
        on.push_back(!isLeftOut(source));
    }
    popups::chooseMany("browse/choose_sources"_i18n, names, on, [this, all = all](const std::vector<bool>& on) {
        for (size_t i = 0; i < on.size(); i++)
            leaveOut(all[i], !on[i]);
        refresh();
    });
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
        item.picture = source.value("local", false) ? "" : images::icon(source["package"]);
        items.push_back(item);
    };
    // Those pinned stand above the rest, and only there. The one used last is found again quickly, and keeps its own place.
    const Json last = settings::get("last_source", nullptr);
    std::vector<Json> top, rest;
    all = Json::array();
    const Json known = words::sources(event);
    // Besides an empty folder for files.
    size_t installed = 0, inLanguage = 0, useful = 0;
    Json local;
    for (const Json& source : known)
    {
        const bool own = source.value("local", false);
        installed += !own;
        if (!isShown(source))
            continue;
        inLanguage += !own;
        all.push_back(source);
        if (isLeftOut(source))
            continue;
        if (own)
            local = source;
        useful += !words::isEmpty(source);
        (isPinned(source) ? top : rest).push_back(source);
    }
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
    std::string language = "none yet";
    for (const Json& source : rest)
    {
        if (source["language"] != language)
        {
            language = source["language"];
            heading(source.value("local", false) ? "browse/local"_i18n : words::language(language));
        }
        add(source, false);
    }
    core::log("screen browse: " + std::to_string(items.size()));
    if (useful > 0)
    {
        list->set(std::move(items), true);
        return place->showContent();
    }
    if (installed == 0)
        place->status()->message("browse/empty"_i18n, "browse/empty_hint"_i18n, "library/to_extensions"_i18n,
            [] { MainScreen::go(MainScreen::Extensions); });
    else if (inLanguage > 0)
        place->status()->message("browse/all_hidden"_i18n, "", "browse/choose_sources"_i18n, [this] { chooseSources(); });
    else
        place->status()->message("browse/other_languages"_i18n, "", "browse/languages"_i18n,
            [this] { chooseLanguages(requests, [this] { refresh(); }); });
    // It says where to put them.
    if (local.is_object())
        place->status()->also("source/local"_i18n, [local] { Screen::open(new SourceScreen(local)); });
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
        if (source.is_object() && !words::isEmpty(source) && std::find(all.begin(), all.end(), source) == all.end())
            all.push_back(source);
    if (all.empty())
        return;
    popups::keyboard("browse/search_all"_i18n, "", [all](const std::string& text) {
        if (!text.empty())
            Screen::open(new SearchAllScreen(text, all));
    });
}

void askForSources(core::Requests& requests, std::function<void(Json)> then)
{
    requests.send({ { "request", "sources" } }, [then](const Json& event) {
        if (failed(event))
            return complain(event);
        Json shown = Json::array();
        for (const Json& source : words::sources(event))
            if (isShown(source) && !words::isEmpty(source) && !isLeftOut(source))
                shown.push_back(source);
        std::stable_partition(shown.begin(), shown.end(), isPinned);
        then(shown);
    });
}

void searchEverywhere(core::Requests& requests, const std::string& text, const moving::Plans& plan)
{
    askForSources(requests, [text, plan](const Json& shown) {
        shown.empty() ? popups::message("browse/empty"_i18n) : Screen::open(new SearchAllScreen(text, shown, plan));
    });
}

SearchAllScreen::SearchAllScreen(const std::string& query, const Json& sources, const moving::Plans& plan)
    : Screen("")
    , query(query)
    , sources(sources)
    , plan(plan)
{
}

brls::View* SearchAllScreen::content()
{
    list = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) {
        const Place place = places[index];
        if (place.manga && plan)
            moving::choose(requests, plan, place.manga);
        else if (place.manga)
            Screen::open(new MangaScreen(place.manga));
        else
            Screen::open(new SourceScreen(parts[place.part].source, query, false, plan));
    };
    return place = new Switcher(list);
}

void SearchAllScreen::onContentAvailable()
{
    button("browse/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    // The other source may write the title in another way.
    if (plan)
        button("moving/search"_i18n, brls::BUTTON_X, [this] {
            popups::keyboard("moving/search"_i18n, query, [this](const std::string& text) {
                if (text.empty())
                    return;
                query = text;
                start();
            });
        });
    start();
}

bool SearchAllScreen::somePinned() const
{
    return std::any_of(sources.begin(), sources.end(), isPinned);
}

void SearchAllScreen::start()
{
    requests.cancelAll();
    parts.clear();
    // Without a pinned one the choice means nothing.
    const bool only = settings::get("search_pinned", false).get<bool>() && somePinned();
    for (const Json& source : sources)
        if (!only || isPinned(source))
            parts.push_back({ source, "browse/searching"_i18n, {}, {} });
    frame->setTitle(brls::getStr(plan ? "moving/results" : only ? "browse/results_pinned" : "browse/results", query));
    core::log("search in " + std::to_string(parts.size()) + " sources");
    list->set({});
    rebuild();
    for (size_t i = 0; i < parts.size(); i++)
    {
        const Json request = { { "request", "browse" }, { "source", parts[i].source["id"] }, { "list", "search" }, { "query", query } };
        requests.send(request, [this, i](const Json& event) {
            Part& part = parts[i];
            part.ended = true;
            if (failed(event))
            {
                part.note = words::problem(event).title;
                return rebuild();
            }
            Json found = event["manga"];
            if (plan)
                found.erase(std::remove_if(found.begin(), found.end(), [this](const Json& manga) { return manga["id"] == plan->from; }), found.end());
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
            core::log("screen search: " + incognito::named(part.source["name"]) + ": " + std::to_string(found.size()));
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
    const bool all      = !settings::get("search_found_only", false).get<bool>();
    places.clear();
    std::vector<Item> items;
    size_t at = 0;
    for (size_t i = 0; i < parts.size(); i++)
    {
        if (!all && parts[i].items.empty())
            continue;
        if (focus.part == i && focus.manga == 0)
            at = items.size();
        Item own { parts[i].source["name"] };
        own.subtitle = words::language(parts[i].source["language"]);
        own.detail   = parts[i].note;
        own.picture  = parts[i].source.value("local", false) ? "" : images::icon(parts[i].source["package"]);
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
    const size_t rows = items.size();
    list->set(std::move(items));
    list->focusOn(at);
    if (rows > 0)
        return place->showContent();
    if (std::any_of(parts.begin(), parts.end(), [](const Part& part) { return !part.ended; }))
        return place->status()->loading();
    core::log("screen search: nothing found");
    place->status()->message("browse/no_results"_i18n, "", "browse/show_all"_i18n, [this] { showAll(true); });
}

void SearchAllScreen::showAll(bool on)
{
    settings::set("search_found_only", !on);
    core::log(on ? "search: all sources shown" : "search: only sources with results shown");
    rebuild();
}

void SearchAllScreen::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (const auto index = list->current(); index && places[*index].manga)
    {
        const Place at = places[*index];
        if (plan)
            choices.push_back({ "moving/open"_i18n, [id = at.manga] { Screen::open(new MangaScreen(id)); } });
        const Part& part  = parts[at.part];
        const size_t k    = std::find(part.ids.begin(), part.ids.end(), at.manga) - part.ids.begin();
        const bool inside = !part.items[k].detail.empty();
        choices.push_back({ inside ? "manga/drop"_i18n : "manga/keep"_i18n,
            [this, id = at.manga] { keeping::turn(requests, id, [this, id](bool on) { mark(id, on); }); } });
    }
    const bool only = settings::get("search_pinned", false).get<bool>();
    if (somePinned())
        choices.push_back({ only ? "browse/search_every"_i18n : "browse/search_pinned"_i18n, [this, only] {
                               settings::set("search_pinned", !only);
                               start();
                           } });
    const bool found = settings::get("search_found_only", false).get<bool>();
    choices.push_back({ found ? "browse/show_all"_i18n : "browse/show_found"_i18n, [this, found] { showAll(found); } });
    popups::menu("browse/more"_i18n, choices);
}

void SearchAllScreen::mark(int64_t id, bool favorite)
{
    for (Part& part : parts)
        for (size_t k = 0; k < part.ids.size(); k++)
            if (part.ids[k] == id)
                part.items[k].detail = favorite ? "source/in_library"_i18n : "";
    rebuild();
}

// Back from a manga's page, where it may have been added or removed.
void SearchAllScreen::onResume()
{
    requests.send({ { "request", "library" } }, [this](const Json& event) {
        if (failed(event))
            return;
        std::set<int64_t> favorites;
        for (const Json& manga : event["library"])
            favorites.insert(manga["id"].get<int64_t>());
        bool changed = false;
        for (Part& part : parts)
            for (size_t k = 0; k < part.ids.size(); k++)
            {
                const std::string now = favorites.count(part.ids[k]) ? "source/in_library"_i18n : "";
                changed |= std::exchange(part.items[k].detail, now) != now;
            }
        if (changed)
            rebuild();
    });
}
