#include "history.hpp"

#include "../images.hpp"
#include "manga.hpp"
#include "reader.hpp"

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
    button("history/details"_i18n, brls::BUTTON_Y, [this] {
        if (const auto index = list->current())
            Screen::open(new MangaScreen(entries[*index].manga));
    });
    button("history/remove"_i18n, brls::BUTTON_X, [this] { forget(); });
    button("history/clear"_i18n, brls::BUTTON_BACK, [this] { menu(); });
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
    Json request = { { "request", "history" } };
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
        return place->status()->message("history/empty"_i18n, "history/empty_hint"_i18n);
    }
    if (first)
        list->set(std::move(items), true);
    else
        list->add(std::move(items));
    core::log("screen history: " + std::to_string(entries.size()));
    place->showContent();
}

void HistoryTab::forget()
{
    const auto index = list->current();
    if (!index)
        return;
    const int64_t manga = entries[*index].manga;
    popups::ask("history/remove_question"_i18n, "history/remove"_i18n, [this, manga] {
        requests.send({ { "request", "forget" }, { "manga", manga } }, [this](const Json& event) {
            complain(event);
            refresh();
        });
    });
}

void HistoryTab::menu()
{
    popups::ask("history/clear_question"_i18n, "history/clear"_i18n, [this] {
        requests.send({ { "request", "forget" } }, [this](const Json& event) {
            complain(event);
            refresh();
        });
    });
}
