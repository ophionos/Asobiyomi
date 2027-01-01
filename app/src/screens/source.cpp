#include "source.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "../ui/keeping.hpp"
#include "../ui/login.hpp"
#include "../ui/views.hpp"
#include "downloads.hpp"
#include "filters.hpp"
#include "manga.hpp"
#include "source_settings.hpp"
#include "ui/TextFit.hpp"

using namespace brls::literals;

static constexpr float GAP = 12, FONT = 20;

SourceScreen::SourceScreen(const Json& source, const std::string& query, bool genre, const moving::Plans& plan)
    : Screen(source.value("name", ""))
    , source(source)
    , query(query)
    , plan(plan)
    , mode(query.empty() ? Popular : Search)
    , genre(genre)
{
}

brls::View* SourceScreen::content()
{
    list = new List(views::saved(views::SOURCES));
    list->onSelect = [this](size_t index) {
        plan ? moving::choose(requests, this->plan, ids[index]) : Screen::open(new MangaScreen(ids[index]));
    };
    list->onEnd    = [this] {
        if (more && !loading)
            load();
    };
    return place = new Switcher(list);
}

// The lists to choose from are at the right of the title.
void SourceScreen::makeTabs()
{
    auto* bar = static_cast<brls::Box*>(frame->getView("brls/applet_frame/hint_box"));
    bar->setMarginTop(0);
    // They end where the covers and the line below them end.
    static_cast<brls::Box*>(frame->getView("brls/applet_frame/header"))->setPaddingRight(0);
    bar->setAlignItems(brls::AlignItems::CENTER);
    const auto tab = [&](std::function<void()> run) {
        auto* button = new brls::Button();
        button->setHeight(56);
        button->setPadding(0, 0, 0, 0);
        button->setMarginLeft(GAP);
        button->setFontSize(FONT);
        button->registerClickAction([run](brls::View*) {
            run();
            return true;
        });
        bar->addView(button);
        return button;
    };
    tabs = { tab([this] { start(Popular); }), tab([this] { start(Latest); }), tab([this] { search(); }) };
    rest = tab([this] { menu(); });
    rest->setText("source/rest"_i18n);
    rest->setWidth(72);
    // The covers get the focus, not the buttons above them.
    frame->setDefaultFocusedIndex(1);
}

void SourceScreen::onContentAvailable()
{
    // Not in the bar: it is full, and the lists have buttons of their own.
    for (const auto& [which, by] : { std::pair { brls::BUTTON_LB, -1 }, std::pair { brls::BUTTON_RB, 1 } })
        registerAction("", which, [this, by = by](brls::View*) {
            step(by);
            return true;
        }, true);
    button("source/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("source/filter"_i18n, brls::BUTTON_Y, [this] { filter(); });
    button("source/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    makeTabs();
    genre ? startGenre() : start(mode);
}

std::string SourceScreen::nameOf(Mode which) const
{
    if (which == Search && mode == Search && !(query.empty() && byGenre.empty()))
        return brls::getStr("source/search_for", query.empty() ? byGenre : query);
    if (which == Popular && source.value("local", false))
        return "source/all_files"_i18n;
    return which == Popular ? "source/popular"_i18n : which == Latest ? "source/latest"_i18n : "source/search"_i18n;
}

void SourceScreen::markTabs()
{
    // The header, without its margins and the space before the name.
    constexpr float ROOM = 1280 - 2 * 30 - 35, TITLE = 28, LONGEST = 260;
    const int font = brls::Application::getDefaultFont();
    float all = 0, widths[3] = {};
    for (size_t i = 0; i < tabs.size(); i++)
    {
        const std::string text = snx::ui::fitLines(nameOf(static_cast<Mode>(i)), LONGEST, font, FONT, 1, 1).text;
        widths[i]              = snx::ui::textWidth(text, font, FONT) + 48;
        tabs[i]->setText(text);
        tabs[i]->setWidth(widths[i]);
        tabs[i]->setStyle(i == mode ? &brls::BUTTONSTYLE_PRIMARY : &brls::BUTTONSTYLE_BORDERED);
        if (i != Latest || source.value("latest", false))
            all += widths[i] + GAP;
    }
    // A long name leaves room for the open one only. The others go into the menu.
    folded = snx::ui::textWidth(title, font, TITLE) + GAP + all > ROOM;
    if (folded)
        all = widths[mode] + 72 + 2 * GAP;
    // The one with the focus may go.
    brls::View* focus = brls::Application::getCurrentFocus();
    const bool above  = focus == rest || std::find(tabs.begin(), tabs.end(), focus) != tabs.end();
    const auto put    = [](brls::View* view, bool on) { view->setVisibility(on ? brls::Visibility::VISIBLE : brls::Visibility::GONE); };
    for (size_t i = 0; i < tabs.size(); i++)
        put(tabs[i], folded ? i == mode : i != Latest || source.value("latest", false));
    put(rest, folded);
    if (above && focus->getVisibility() == brls::Visibility::GONE)
        brls::Application::giveFocus(tabs[mode]);
    frame->setTitle(snx::ui::fitLines(title, ROOM - all - GAP, font, TITLE, 1, 1).text);
}

void SourceScreen::step(int by)
{
    int next = mode + by;
    if (next == Latest && !source.value("latest", false))
        next += by;
    if (next < Popular || next > Search)
        return;
    if (next == Search && query.empty() && filters.empty())
        return search();
    start(static_cast<Mode>(next));
}

void SourceScreen::start(Mode mode, bool fresh)
{
    this->mode = mode;
    markTabs();
    requests.cancel(running);
    page = 0;
    ids.clear();
    titles.clear();
    places.clear();
    seen.clear();
    place->status()->loading();
    list->set({});
    load(fresh);
}

void SourceScreen::load(bool fresh)
{
    loading                   = true;
    before                    = seen.size();
    shown                     = ids.size();
    static const char* LISTS[] = { "popular", "latest", "search" };
    Json request = { { "request", "browse" }, { "source", source["id"] }, { "list", LISTS[mode] }, { "page", page + 1 }, { "parts", true }, { "fresh", fresh } };
    if (mode == Search)
    {
        request["query"]   = query;
        request["filters"] = filters;
    }
    running = requests.send(request, [this](const Json& event) { show(event); });
}

void SourceScreen::offerLogin(const Json& event)
{
    place->status()->message("login/needed"_i18n, event.value("detail", ""), "login/open"_i18n, [this] {
        place->status()->loading();
        login::open(requests, source["id"], [this] { start(mode, true); });
    });
    place->status()->also("status/retry"_i18n, [this] { start(mode); });
}

Item SourceScreen::item(size_t index) const
{
    Item item { titles[index] };
    item.picture = images::cover(ids[index]);
    item.detail  = favorites.count(ids[index]) ? "source/in_library"_i18n : "";
    return item;
}

void SourceScreen::show(const Json& event)
{
    // A long page comes in parts.
    const bool part = event.value("event", "") == "part";
    loading         = part;
    if (failed(event))
    {
        if (ids.empty())
        {
            place->status()->error("source", event, [this] { start(mode); });
            if (event.value("error", "") == "login" && login::offered())
                offerLogin(event);
            return;
        }
        // What is there stays. Scrolling asks again.
        return complain(event);
    }
    const size_t first = ids.size();
    const bool hide    = settings::get("hide_in_library", false).get<bool>();
    std::vector<Item> items;
    for (const Json& manga : event["manga"])
    {
        const int64_t id = manga["id"];
        // Sites repeat a manga when their list moves while it is read.
        if (!seen.insert(id).second || (plan && id == plan->from))
            continue;
        const bool favorite = manga.value("favorite", false);
        if (favorite && hide)
            continue;
        places.emplace(id, ids.size());
        ids.push_back(id);
        titles.push_back(manga["title"]);
        if (favorite)
            favorites.insert(id);
        items.push_back(item(ids.size() - 1));
    }
    if (!part)
    {
        page++;
        // A page with nothing new ends the list, or it would never stop.
        more = event.value("more", false) && seen.size() > before;
        core::log("screen source: " + std::to_string(ids.size()) + " after page " + std::to_string(page) + ", " + views::name(views::SOURCES) + core::memory());
        // All of this page is hidden, and nobody can scroll to the next one.
        if (more && ids.size() == shown)
            return load();
        if (ids.empty() && !seen.empty())
            return place->status()->message("source/all_hidden"_i18n, "source/all_hidden_hint"_i18n);
        if (ids.empty() && mode != Search && source.value("local", false))
            return place->status()->message("source/no_files"_i18n, "source/no_files_hint"_i18n, "source/reload"_i18n, [this] { start(mode, true); });
        if (ids.empty())
            return place->status()->message("source/empty"_i18n, mode == Search ? "source/empty_hint"_i18n : "");
    }
    if (items.empty())
        return;
    if (first == 0)
        list->set(std::move(items));
    else
        list->add(std::move(items));
    place->showContent();
}

void SourceScreen::search()
{
    popups::keyboard("source/search"_i18n, query, [this](const std::string& text) {
        query = text;
        start(Search);
    });
}

// Turns on the filter with this name, as Mihon does: a switch in a group, or one of several values. False if there is none.
static bool turnOn(Json& filters, const std::string& name)
{
    const auto same = [&name](const Json& other) {
        const auto lower = [](unsigned char c) { return c < 128 ? std::tolower(c) : c; };
        const std::string text = other.is_string() ? other.get<std::string>() : "";
        return std::equal(text.begin(), text.end(), name.begin(), name.end(), [&](char a, char b) { return lower(a) == lower(b); });
    };
    for (Json& filter : filters)
    {
        const std::string kind = filter.value("kind", "");
        if (kind == "group" && filter.contains("children"))
            for (Json& child : filter["children"])
            {
                const std::string kind = child.value("kind", "");
                if ((kind != "checkbox" && kind != "tristate") || !same(child.value("name", Json())))
                    continue;
                child["state"] = kind == "checkbox" ? Json(true) : Json(1);
                return true;
            }
        if (kind == "select" && filter.contains("options"))
            for (size_t i = 0; i < filter["options"].size(); i++)
                if (same(filter["options"][i]))
                {
                    filter["state"] = i;
                    return true;
                }
    }
    return false;
}

// Many sites find nothing when a genre is searched for as a text.
void SourceScreen::startGenre()
{
    markTabs();
    place->status()->loading();
    running = requests.send({ { "request", "filters" }, { "source", source["id"] } }, [this](const Json& event) {
        genre    = false;
        Json all = failed(event) ? Json::array() : event["filters"];
        const bool found = turnOn(all, query);
        core::log(found ? "a genre: with a filter" : "a genre: as a text");
        if (found)
        {
            filters = all;
            byGenre = std::exchange(query, "");
        }
        start(Search);
    });
}

// Into the library, or out of it.
void SourceScreen::keep(size_t index)
{
    const int64_t id = ids[index];
    keeping::turn(requests, id, [this, id](bool on) {
        on ? void(favorites.insert(id)) : void(favorites.erase(id));
        if (const auto at = places.find(id); at != places.end())
            list->change(at->second, item(at->second));
    });
}

void SourceScreen::filter()
{
    const auto open = [this](const Json& all) {
        Screen::open(new FilterScreen(all, [this](const Json& changed) {
            filters = changed;
            byGenre.clear();
            start(Search);
        }));
    };
    if (!filters.empty())
        return open(filters);
    if (std::exchange(asked, true))
        return;
    requests.send({ { "request", "filters" }, { "source", source["id"] } }, [this, open](const Json& event) {
        asked = false;
        // The user went on to something else.
        if (!inFront())
            return;
        if (failed(event))
            return complain(event);
        if (event["filters"].empty())
            return popups::message("source/no_filters"_i18n);
        open(event["filters"]);
    });
}

void SourceScreen::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (const auto index = list->current(); index && plan)
        choices.push_back({ "moving/open"_i18n, [id = ids[*index]] { Screen::open(new MangaScreen(id)); } });
    if (const auto index = list->current())
        choices.push_back({ favorites.count(ids[*index]) ? "manga/drop"_i18n : "manga/keep"_i18n, [this, index = *index] { keep(index); } });
    if (folded)
        for (const Mode which : { Popular, Latest, Search })
            if (which != mode && (which != Latest || source.value("latest", false)))
                choices.push_back({ nameOf(which), [this, which] { which == Search ? search() : start(which); } });
    if (source.value("configurable", false))
        choices.push_back({ "source/settings"_i18n, [this] { Screen::open(new SourceSettingsScreen(source)); } });
    if (!filters.empty())
        choices.push_back({ "source/reset_filters"_i18n, [this] {
                               filters = Json::array();
                               byGenre.clear();
                               start(mode);
                           } });
    choices.push_back({ "source/reload"_i18n, [this] { start(mode, true); } });
    choices.push_back({ "views/title"_i18n, [this] { views::choose(views::SOURCES, list); } });
    popups::menu(title, choices);
}

void SourceScreen::onResume()
{
    requests.send({ { "request", "library" } }, [this](const Json& event) {
        if (failed(event) || ids.empty())
            return;
        auto old = std::move(favorites);
        favorites.clear();
        for (const Json& manga : event["library"])
        {
            const int64_t id = manga["id"];
            favorites.insert(id);
            // What is left there was taken out of the library.
            if (old.erase(id) == 0)
                old.insert(id);
        }
        for (const int64_t id : old)
            if (const auto at = places.find(id); at != places.end())
                list->change(at->second, item(at->second));
    });
}

static void chooseLanguages(const std::vector<std::string>& codes, std::function<void()> done)
{
    std::vector<std::string> names;
    std::vector<bool> on;
    for (const std::string& code : codes)
    {
        names.push_back(words::language(code));
        on.push_back(settings::showsLanguage(code));
    }
    popups::chooseMany("browse/languages"_i18n, names, on, [done, codes](const std::vector<bool>& on) {
        Json chosen = Json::array();
        for (size_t i = 0; i < on.size(); i++)
            if (on[i])
                chosen.push_back(codes[i]);
        settings::set("languages", chosen);
        done();
    });
}

void chooseLanguages(core::Requests& requests, std::function<void()> done)
{
    requests.send({ { "request", "languages" } }, [done](const Json& event) {
        // The common ones, then whatever else is chosen, installed or offered. "pt" stands for "pt-BR" too.
        std::vector<std::string> codes = { "all", "en", "ar", "bg", "bn", "ca", "cs", "da", "de", "el", "es", "fa", "fi", "fr",
            "he", "hi", "hu", "id", "it", "ja", "ko", "ms", "nl", "no", "pl", "pt", "ro", "ru",
            "sv", "th", "tl", "tr", "uk", "vi", "zh" };
        const auto add = [&codes](const std::string& code) {
            const std::string base = code.substr(0, code.find_first_of("-_"));
            if (std::none_of(codes.begin(), codes.end(), [&](const std::string& known) { return known == code || known == base; }))
                codes.push_back(code);
        };
        for (const std::string& code : settings::languages())
            add(code);
        if (!failed(event))
            for (const Json& code : event["languages"])
                add(code);
        chooseLanguages(codes, done);
    });
}
