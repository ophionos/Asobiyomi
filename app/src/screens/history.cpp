#include "history.hpp"

#include <algorithm>

#include "../images.hpp"
#include "downloads.hpp"
#include "manga.hpp"
#include "reader.hpp"
#include "statistics.hpp"

using namespace brls::literals;

HistoryTab::HistoryTab()
{
    list = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) {
        // The chapter where it stopped, or the one after it.
        requests.send({ { "request", "manga" }, { "id", entries[index].manga } }, [this, index](const Json& event) {
            if (failed(event))
                return complain(event);
            const bool next = event["next"].is_object();
            openReader(next ? event["next"]["id"].get<int64_t>() : entries[index].chapter);
        });
    };
    list->onEnd = [this] {
        if (more && !loading)
            load();
    };
    place = new Switcher(list);
    addView(place);
    button("library/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("history/details"_i18n, brls::BUTTON_Y, [this] {
        if (const auto index = list->current())
            Screen::open(new MangaScreen(entries[*index].manga));
    });
    button("library/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    refresh();
}

void HistoryTab::refresh()
{
    requests.cancelAll();
    entries.clear();
    day = 0;
    load();
}

void HistoryTab::load()
{
    loading      = true;
    Json request = { { "request", "history" }, { "query", query } };
    if (!entries.empty())
        request["before"] = entries.back().at;
    requests.send(request, [this](const Json& event) { show(event); });
}

void HistoryTab::show(const Json& event)
{
    loading = false;
    if (failed(event))
        return place->status()->error("history", event, [this] { refresh(); });
    const bool first = entries.empty();
    more             = event["more"];
    std::vector<Item> items;
    for (const Json& read : event["history"])
    {
        const int64_t at = read["at"];
        if (words::dayNumber(at) != day)
        {
            day = words::dayNumber(at);
            Item heading { words::day(at) };
            heading.heading = true;
            items.push_back(heading);
            entries.push_back({ 0, 0, at });
        }
        entries.push_back({ read["manga"], read["chapter"], at });
        Item item { read["title"] };
        item.subtitle = read["name"];
        item.detail   = words::time(at);
        item.picture  = images::cover(read["manga"]);
        items.push_back(item);
    }
    if (entries.empty())
    {
        core::log("screen history: 0");
        list->set({});
        if (!query.empty())
            return place->status()->message(brls::getStr("library/nothing_found", query), "", "library/show_all"_i18n, [this] {
                query.clear();
                refresh();
            });
        return place->status()->message("history/empty"_i18n, "history/empty_hint"_i18n);
    }
    if (first)
        list->set(std::move(items), true);
    else
        list->add(std::move(items));
    // Without the days: how many of those there are depends on the clock.
    core::log("screen history: " + std::to_string(std::count_if(entries.begin(), entries.end(), [](const Entry& entry) { return entry.chapter != 0; })));
    place->showContent();
}

void HistoryTab::search()
{
    popups::keyboard("history/search"_i18n, query, [this](const std::string& text) {
        query = text;
        refresh();
    });
}

void HistoryTab::forget(Json what)
{
    what["request"] = "forget";
    requests.send(what, [this](const Json& event) {
        complain(event);
        refresh();
    });
}

void HistoryTab::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry(),
        { "statistics/title"_i18n, [] { Screen::open(new StatisticsScreen()); } } };
    if (const auto index = list->current())
    {
        const Entry entry = entries[*index];
        choices.push_back({ "history/remove_chapter"_i18n, [this, entry] { forget({ { "chapter", entry.chapter } }); } });
        choices.push_back({ "history/remove_manga"_i18n, [this, entry] {
                               popups::ask("history/remove_question"_i18n, "history/remove"_i18n,
                                   [this, entry] { forget({ { "manga", entry.manga } }); });
                           } });
    }
    choices.push_back({ "history/clear"_i18n,
        [this] { popups::ask("history/clear_question"_i18n, "history/clear"_i18n, [this] { forget(Json::object()); }); } });
    popups::menu("library/more"_i18n, choices);
}
