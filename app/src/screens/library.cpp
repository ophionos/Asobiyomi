#include "library.hpp"

#include <algorithm>
#include <chrono>
#include <random>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/categories.hpp"
#include "../ui/update_line.hpp"
#include "../ui/views.hpp"
#include "browse.hpp"
#include "categories.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "manga.hpp"
#include "matches.hpp"
#include "stores.hpp"

using namespace brls::literals;

static const std::vector<std::string> SORTS = { "title", "added", "read", "checked", "unread", "latest", "found", "chapters", "score", "random" };
// The core's names for what the library can be narrowed down to. Where someone is logged in, `TRACKED` and the service come after them.
static const std::vector<std::string> FILTERS = { "downloaded", "unread", "started", "bookmarked", "completed" };
static const std::string TRACKED = "tracked_";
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
    list->setColumns(views::columns());
    list->onSelect = [this](size_t index) { choosing ? pick(index) : Screen::open(new MangaScreen(ids[index])); };
    place = new Switcher(list);
    addView(new UpdateLine());
    addView(row = new TabRow());
    row->onSelect = [this](size_t index) { open(index); };
    row->onStep   = [this](int by) { step(by); };
    // Or someone wonders where the others are.
    addView(shownOnly = new brls::Label());
    shownOnly->setFontSize(18);
    shownOnly->setMargins(14, 24, 4, 44);
    shownOnly->setTextColor(brls::Application::getTheme()["brls/accent"]);
    addView(place);
    // Not in the bar: the row of categories shows both.
    for (const auto& [which, by] : { std::pair { brls::BUTTON_LB, -1 }, std::pair { brls::BUTTON_RB, 1 } })
        registerAction("", which, [this, by = by](brls::View*) {
            step(by);
            return true;
        }, true);
    button("library/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("library/sort"_i18n, brls::BUTTON_Y, [this] { sort(); });
    button("library/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    const Json only = settings::get(ONLY, Json::array()), without = settings::get(NOT, Json::array());
    for (const auto& [names, state] : { std::pair { only, 1 }, std::pair { without, 2 } })
        for (const Json& name : names)
            if (name.is_string())
                filters.emplace(name, state);
    refresh();
}

void LibraryTab::refresh()
{
    const std::string by = settings::get("library_sort", "title");
    const bool down      = settings::get("library_down", false);
    requests.cancelAll();
    list->reshape(views::saved(views::LIBRARY)); // the settings may have been reset
    list->setColumns(views::columns());
    sayAbove();
    Json request = { { "request", "library" }, { "sort", by }, { "down", down }, { "query", query }, { "local", words::source("") }, { "seed", settings::get("library_seed", 0) }, { "tab", settings::get("library_tab", 0) }, { "each", settings::get("category_sort", false) } };
    // The core passes over a service where nobody is logged in.
    for (const auto& [name, state] : filters)
        request[name] = state == 1;
    if (settings::downloadedOnly())
        request["downloaded"] = true;
    requests.send(request, [this](const Json& event) { show(event); });
}

// What can be filtered by now, with its words.
std::vector<std::pair<std::string, LibraryTab::Filter>> LibraryTab::offered() const
{
    std::vector<std::pair<std::string, Filter>> all;
    for (const std::string& name : FILTERS)
        all.push_back({ name, { brls::getStr("library/only_" + name), brls::getStr("library/not_" + name) } });
    for (const Json& one : trackers)
    {
        const std::string name = one["name"];
        all.push_back({ TRACKED + one["service"].get<std::string>(), { brls::getStr("library/only_tracked", name), brls::getStr("library/not_tracked", name) } });
    }
    return all;
}

int LibraryTab::stateOf(const std::string& filter) const
{
    const auto found = filters.find(filter);
    return found == filters.end() ? 0 : found->second;
}

bool LibraryTab::filtered() const
{
    const auto all = offered();
    return std::any_of(all.begin(), all.end(), [this](const auto& one) { return stateOf(one.first) != 0; });
}

void LibraryTab::sayAbove()
{
    std::string words;
    for (const auto& [name, label] : offered())
        if (const int state = stateOf(name))
            words += (words.empty() ? "" : ", ") + (state == 1 ? label.only : label.without);
    if (!words.empty())
        words = brls::getStr("library/shown_only", words);
    if (choosing)
        words = words::amount("library/chosen", static_cast<int64_t>(chosen.size()));
    shownOnly->setText(words);
    shownOnly->setVisibility(words.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
}

static std::string nameOf(const Json& tab)
{
    return tab["id"] == 0 ? "categories/default"_i18n : tab["name"].get<std::string>();
}

void LibraryTab::sayTabs()
{
    // Numbers always if the user wants them, else only when they say where something was found.
    const bool numbers = settings::get("category_numbers", false) || !query.empty() || settings::downloadedOnly() || filtered();
    std::vector<std::string> names;
    for (const Json& one : tabs)
    {
        const std::string name = nameOf(one);
        names.push_back(numbers ? brls::getStr("categories/tab_count", name, one["count"].get<int64_t>()) : name);
    }
    row->show(std::move(names), tab);
}

void LibraryTab::open(size_t index)
{
    if (choosing || index >= tabs.size() || index == tab)
        return;
    tab    = index;
    turned = true;
    settings::set("library_tab", tabs[tab]["id"]);
    sayTabs();
    refresh();
}

void LibraryTab::step(int by)
{
    if (by < 0 ? tab > 0 : tab + 1 < tabs.size())
        open(tab + by);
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
    std::set<int64_t> still;
    withDownloads.clear();
    tabs  = event["tabs"];
    total = event["total"];
    sortedBy   = event["sort"];
    sortedDown = event["down"];
    tab   = 0;
    forSources = event["for_sources"];
    trackers   = event["trackers"];
    for (size_t i = 0; i < tabs.size(); i++)
        if (tabs[i]["id"] == event["tab"])
            tab = i;
    sayTabs();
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
        if (manga["downloaded"] != 0)
            withDownloads.insert(now.back());
        if (chosen.count(now.back()))
        {
            item.chosen = true;
            still.insert(now.back());
        }
        items.push_back(item);
    }
    // What has gone meanwhile can't be meant any more.
    chosen = std::move(still);
    sayAbove();
    core::log("screen library: " + std::to_string(now.size()) + ", " + views::name(views::LIBRARY)
        + (tabs.empty() ? "" : fmt::format(", category {} of {}", tab + 1, tabs.size())) + ", by " + sortedBy + (sortedDown ? " reversed" : ""));
    const bool same = now == ids;
    const bool stay = !std::exchange(turned, false);
    ids             = std::move(now);
    this->items     = items;
    if (ids.empty())
    {
        choose(false);
        return empty();
    }
    if (same)
        list->change(std::move(items));
    else
        list->set(std::move(items), stay);
    place->showContent();
}

void LibraryTab::empty()
{
    list->set({});
    if (query.empty() && filtered())
        return place->status()->message(tabs.empty() ? "library/none_fit"_i18n : "categories/none_fit"_i18n, "", "library/show_all"_i18n, [this] {
            filters.clear();
            settings::set(ONLY, Json::array());
            settings::set(NOT, Json::array());
            refresh();
        });
    if (!query.empty())
    {
        const std::string words = brls::getStr(tabs.empty() ? "library/nothing_found" : "categories/not_found", query);
        const auto showAll      = [this] {
            query.clear();
            refresh();
        };
        // "-word" alone is nothing that a source could look for.
        if (forSources.empty())
            return place->status()->message(words, "", "library/show_all"_i18n, showAll);
        place->status()->message(words, "", "browse/search_all"_i18n, [this] { searchEverywhere(requests, forSources); });
        place->status()->also("library/show_all"_i18n, showAll);
        return;
    }
    if (total > 0 && settings::downloadedOnly())
        return place->status()->message(tabs.empty() ? "library/none_downloaded"_i18n : "categories/none_downloaded"_i18n, "", "library/show_everything"_i18n, [this] {
            MainScreen::showOnlyDownloaded(false);
            refresh();
        });
    if (total > 0)
        return place->status()->message("categories/none_here"_i18n, "categories/none_here_hint"_i18n);
    // What to do next depends on how far the user is.
    requests.send({ { "request", "sources" } }, [this](const Json& event) {
        if (!failed(event) && !std::all_of(event["sources"].begin(), event["sources"].end(), words::isEmpty))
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

// The order of the whole library, or if each category has its own, of the one that is open.
void LibraryTab::sort()
{
    std::vector<popups::Choice> choices;
    const bool own         = settings::get("category_sort", false) && !tabs.empty();
    const int64_t category = own ? tabs[tab]["id"].get<int64_t>() : 0;
    const auto use         = [this, category](const std::string& sort, bool down) {
        if (category != 0)
        {
            changes.send({ { "request", "sort_category" }, { "category", category }, { "sort", sort }, { "down", down } }, [this](const Json& event) {
                complain(event);
                refresh();
            });
            return;
        }
        settings::set("library_sort", sort);
        settings::set("library_down", down);
        refresh();
    };
    int selected = 0;
    for (const std::string& sort : SORTS)
    {
        if (sort == "score" && trackers.empty() && sort != sortedBy)
            continue;
        if (sort == sortedBy)
            selected = static_cast<int>(choices.size());
        choices.push_back({ brls::getStr("library/sort_" + sort), [use, sort] {
                               // Another order each time it is chosen, and the same one until then.
                               if (sort == "random")
                                   settings::set("library_seed", now());
                               use(sort, false);
                           } });
    }
    choices.push_back({ "library/turn_around"_i18n, [this, use] { use(sortedBy, !sortedDown); } });
    popups::menu(own ? brls::getStr("library/sort_this", nameOf(tabs[tab])) : "library/sort"_i18n, choices, selected);
}

void LibraryTab::menu()
{
    std::vector<popups::Choice> choices = {
        DownloadsScreen::entry(),
        { "library/update"_i18n, [this] { update(); } },
        { "library/filter"_i18n, [this] { filter(); } },
        { "views/title"_i18n, [this] { view(); } },
    };
    choices.push_back({ "categories/title"_i18n, [] { Screen::open(new CategoriesScreen()); } });
    if (!ids.empty())
    {
        choices.push_back({ "manga/choose_several"_i18n, [this, at = list->current()] {
                               choose(true);
                               if (at)
                                   pick(*at);
                           } });
        choices.push_back({ "library/any"_i18n, [this] { openAny(); } });
    }
    popups::menu("library/more"_i18n, choices);
}

void LibraryTab::view()
{
    std::vector<popups::Choice> also;
    if (views::saved(views::LIBRARY) != List::MangaRows)
        also.push_back({ "views/columns"_i18n, [this] { views::chooseColumns(list); } });
    also.push_back({ "library/marks"_i18n, [this] { chooseMarks(); } });
    views::choose(views::LIBRARY, list, also);
}

// With categories: all manga, or those in the open one.
void LibraryTab::update()
{
    if (tabs.empty())
        return updateLibrary(requests);
    popups::menu("library/update"_i18n,
        { { "library/update_all"_i18n, [this] { updateLibrary(requests); } },
            { "categories/update"_i18n, [this, id = tabs[tab]["id"].get<int64_t>()] { updateLibrary(requests, id); } } });
}

void LibraryTab::filter()
{
    std::vector<std::string> names, labels;
    std::vector<int> states;
    for (const auto& [name, label] : offered())
    {
        names.push_back(name);
        labels.push_back(label.only);
        states.push_back(stateOf(name));
    }
    popups::chooseStates("library/filter"_i18n, labels, states, [this, names](std::vector<int> chosen) {
        // One for a service that isn't there now stays for later.
        for (size_t i = 0; i < names.size(); i++)
            if (chosen[i])
                filters[names[i]] = chosen[i];
            else
                filters.erase(names[i]);
        Json only = Json::array(), without = Json::array();
        for (const auto& [name, state] : filters)
            (state == 1 ? only : without).push_back(name);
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
    }, "library/search_hint"_i18n);
}

void LibraryTab::choose(bool on)
{
    if (on == std::exchange(choosing, on))
        return;
    core::log(on ? "choosing manga" : "chose manga");
    chosen.clear();
    sayAbove();
    row->rest(on);
    if (on)
    {
        // On the list, so that they come before those of the tab.
        const auto button = [this](const std::string& label, brls::ControllerButton which, std::function<void()> run) {
            whileChoosing.push_back(list->registerAction(label, which, [this, run](brls::View*) {
                if (choosing)
                    run();
                return true;
            }));
        };
        button("manga/choose_all"_i18n, brls::BUTTON_X, [this] { pickAll(false); });
        button("manga/with_these"_i18n, brls::BUTTON_Y, [this] { chosenMenu(); });
        button("library/choose_others"_i18n, brls::BUTTON_BACK, [this] { pickAll(true); });
        button("manga/choose_none"_i18n, brls::BUTTON_B, [this] { choose(false); });
        brls::Application::getGlobalHintsUpdateEvent()->fire();
        return;
    }
    for (Item& item : items)
        item.chosen = false;
    if (!items.empty())
        list->change(items);
    // Later: one of them may be running right now.
    brls::sync([this, there = std::weak_ptr<bool>(alive), actions = std::exchange(whileChoosing, {})] {
        if (there.expired())
            return;
        for (const auto action : actions)
            list->unregisterAction(action);
        brls::Application::getGlobalHintsUpdateEvent()->fire();
    });
}

void LibraryTab::pick(size_t index)
{
    if (index >= ids.size())
        return;
    if (!chosen.erase(ids[index]))
        chosen.insert(ids[index]);
    items[index].chosen = chosen.count(ids[index]) != 0;
    list->change(index, items[index]);
    sayAbove();
}

// `around`: those that aren't, instead of those that are.
void LibraryTab::pickAll(bool around)
{
    for (size_t i = 0; i < ids.size(); i++)
    {
        items[i].chosen = !around || !items[i].chosen;
        items[i].chosen ? void(chosen.insert(ids[i])) : void(chosen.erase(ids[i]));
    }
    list->change(items);
    sayAbove();
}

void LibraryTab::change(Json request, std::function<void(const Json&)> after)
{
    request["manga"] = chosen;
    choose(false);
    changes.send(request, [this, after](const Json& event) {
        complain(event);
        if (after && !failed(event))
            after(event);
        refresh();
    });
}

void LibraryTab::chosenMenu()
{
    if (chosen.empty())
        return popups::message("library/choose_manga"_i18n);
    const auto count = static_cast<int64_t>(chosen.size());
    // Asked first: nobody could bring back what was read of so many.
    const auto mark = [this, count](bool on) {
        return [this, count, on] {
            popups::ask(words::amount(on ? "library/read_question" : "library/unread_question", count),
                on ? "manga/mark_read"_i18n : "manga/mark_unread"_i18n, [this, on] { change({ { "request", "read" }, { "on", on } }); });
        };
    };
    popups::menu(words::amount("library/chosen", count),
        { { "manga/mark_read"_i18n, mark(true) },
            { "manga/mark_unread"_i18n, mark(false) },
            { "downloads/menu"_i18n, [this] { downloadChosen(); } },
            { "categories/choose"_i18n, [this] { sortChosen(); } },
            { "moving/title"_i18n, [this] { moveChosen(); } },
            { "manga/drop"_i18n, [this] { removeChosen(); } } });
}

void LibraryTab::downloadChosen()
{
    const auto fetch = [this](int count) {
        return [this, count] {
            change({ { "request", "download" }, { "next", count } },
                [](const Json& event) { popups::message(words::amount("downloads/added", event["count"])); });
        };
    };
    popups::menu("library/download_each"_i18n,
        { { "downloads/next_one"_i18n, fetch(1) },
            { brls::getStr("downloads/next_some", 5), fetch(5) },
            { brls::getStr("downloads/next_some", 10), fetch(10) },
            { "downloads/unread"_i18n, fetch(0) } });
}

void LibraryTab::sortChosen()
{
    categories::choose(changes, { chosen.begin(), chosen.end() }, "hints/save"_i18n,
        [this](const Json& add, const Json& remove) {
            change({ { "request", "categorize" }, { "add", add }, { "remove", remove } });
        },
        [] { Screen::open(new CategoriesScreen()); });
}

void LibraryTab::moveChosen()
{
    std::vector<Leaving> manga;
    for (size_t i = 0; i < ids.size(); i++)
        if (chosen.count(ids[i]))
            manga.push_back({ ids[i], items[i].title });
    choose(false);
    findMatches(changes, std::move(manga));
}

void LibraryTab::removeChosen()
{
    const auto count  = static_cast<int64_t>(chosen.size());
    const auto remove = [this, count](bool downloads) {
        return [this, count, downloads] {
            change({ { "request", "favorite" }, { "on", false }, { "downloads", downloads } },
                [count](const Json&) { popups::message(words::amount("library/dropped", count)); });
        };
    };
    const std::string question = words::amount("library/drop_question", count);
    const bool any = std::any_of(chosen.begin(), chosen.end(), [this](int64_t id) { return withDownloads.count(id) != 0; });
    if (!any)
        return popups::ask(question, "manga/drop"_i18n, remove(false));
    popups::menu(question, { { "library/drop_keep"_i18n, remove(false) }, { "library/drop_delete"_i18n, remove(true) } });
}
