#include "source.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../settings.hpp"
#include "filters.hpp"
#include "manga.hpp"
#include "source_settings.hpp"

using namespace brls::literals;

SourceScreen::SourceScreen(const Json& source, const std::string& query)
    : Screen(source.value("name", ""))
    , source(source)
    , query(query)
    , mode(query.empty() ? Popular : Search)
{
}

brls::View* SourceScreen::content()
{
    auto* box = new brls::Box(brls::Axis::COLUMN);
    auto* bar = new brls::Box(brls::Axis::ROW);
    bar->setHeight(84);
    bar->setPadding(6, 40, 6, 40);
    const auto tab = [&](const std::string& label, std::function<void()> run) {
        auto* button = new brls::Button();
        button->setText(label);
        button->setHeight(72);
        button->setMinWidth(170);
        button->setMarginRight(12);
        button->setFontSize(20);
        button->registerClickAction([run](brls::View*) {
            run();
            return true;
        });
        bar->addView(button);
        tabs.push_back(button);
    };
    tab("source/popular"_i18n, [this] { start(Popular); });
    tab("source/latest"_i18n, [this] { start(Latest); });
    tab("source/search"_i18n, [this] { search(); });
    if (!source.value("latest", false))
        tabs[Latest]->setVisibility(brls::Visibility::GONE);
    box->addView(bar);

    list = new List(List::Covers);
    list->onSelect = [this](size_t index) { Screen::open(new MangaScreen(ids[index])); };
    list->onEnd    = [this] {
        if (more && !loading)
            load();
    };
    place = new Switcher(list);
    box->addView(place);
    // The covers get the focus, not the buttons.
    box->setDefaultFocusedIndex(1);
    return box;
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
    start(mode);
}

void SourceScreen::markTabs()
{
    for (size_t i = 0; i < tabs.size(); i++)
        tabs[i]->setStyle(i == mode ? &brls::BUTTONSTYLE_PRIMARY : &brls::BUTTONSTYLE_BORDERED);
    tabs[Search]->setText(mode == Search && !query.empty() ? brls::getStr("source/search_for", query) : "source/search"_i18n);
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

void SourceScreen::start(Mode mode)
{
    this->mode = mode;
    markTabs();
    requests.cancel(running);
    page = 0;
    ids.clear();
    titles.clear();
    place->status()->loading();
    list->set({});
    load();
}

void SourceScreen::load()
{
    loading                   = true;
    static const char* LISTS[] = { "popular", "latest", "search" };
    Json request = { { "request", "browse" }, { "source", source["id"] }, { "list", LISTS[mode] }, { "page", page + 1 } };
    if (mode == Search)
    {
        request["query"]   = query;
        request["filters"] = filters;
    }
    running = requests.send(request, [this](const Json& event) { show(event); });
}

std::vector<Item> SourceScreen::itemsFrom(size_t first) const
{
    std::vector<Item> items;
    for (size_t i = first; i < ids.size(); i++)
    {
        Item item { titles[i] };
        item.picture = images::cover(ids[i]);
        item.detail  = favorites.count(ids[i]) ? "source/in_library"_i18n : "";
        items.push_back(item);
    }
    return items;
}

void SourceScreen::show(const Json& event)
{
    loading = false;
    if (failed(event))
    {
        if (ids.empty())
            return place->status()->error("source", event, [this] { start(mode); });
        // What is there stays. Scrolling asks again.
        return complain(event);
    }
    page++;
    const size_t first = ids.size();
    for (const Json& manga : event["manga"])
    {
        const int64_t id = manga["id"];
        // Sites repeat a manga when their list moves while it is read.
        if (std::find(ids.begin(), ids.end(), id) != ids.end())
            continue;
        ids.push_back(id);
        titles.push_back(manga["title"]);
        if (manga.value("favorite", false))
            favorites.insert(id);
    }
    // A page with nothing new ends the list, or it would never stop.
    more = event.value("more", false) && ids.size() > first;
    core::log("screen source: " + std::to_string(ids.size()) + " after page " + std::to_string(page));
    if (ids.empty())
        return place->status()->message("source/empty"_i18n, mode == Search ? "source/empty_hint"_i18n : "");
    if (first == 0)
        list->set(itemsFrom(0));
    else
        list->add(itemsFrom(first));
    place->showContent();
}

void SourceScreen::search()
{
    popups::keyboard("source/search"_i18n, query, [this](const std::string& text) {
        query = text;
        start(Search);
    });
}

void SourceScreen::filter()
{
    const auto open = [this](const Json& all) {
        Screen::open(new FilterScreen(all, [this](const Json& changed) {
            filters = changed;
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
    std::vector<popups::Choice> choices;
    if (source.value("configurable", false))
        choices.push_back({ "source/settings"_i18n, [this] { Screen::open(new SourceSettingsScreen(source)); } });
    if (!filters.empty())
        choices.push_back({ "source/reset_filters"_i18n, [this] {
                               filters = Json::array();
                               start(mode);
                           } });
    choices.push_back({ "source/reload"_i18n, [this] { start(mode); } });
    popups::menu(title, choices);
}

void SourceScreen::onResume()
{
    requests.send({ { "request", "library" } }, [this](const Json& event) {
        if (failed(event) || ids.empty())
            return;
        favorites.clear();
        for (const Json& manga : event["library"])
            favorites.insert(manga["id"].get<int64_t>());
        list->change(itemsFrom(0));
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
