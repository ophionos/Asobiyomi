#include "statistics.hpp"

#include <cmath>

using namespace brls::literals;

static std::string duration(int64_t milliseconds)
{
    const int64_t minutes = milliseconds / 60000, hours = minutes / 60;
    if (milliseconds <= 0)
        return "statistics/none"_i18n;
    if (minutes == 0)
        return "statistics/under_a_minute"_i18n;
    if (hours == 0)
        return brls::getStr("statistics/minutes", minutes);
    if (hours < 24)
        return brls::getStr("statistics/hours", hours, minutes % 60);
    return brls::getStr("statistics/days", hours / 24, hours % 24);
}

StatisticsScreen::StatisticsScreen()
    : Screen("statistics/title"_i18n)
{
}

brls::View* StatisticsScreen::content()
{
    list  = new List(List::Rows);
    place = new Switcher(list);
    return place;
}

void StatisticsScreen::onContentAvailable()
{
    load();
}

void StatisticsScreen::load()
{
    place->status()->loading();
    requests.send({ { "request", "statistics" } }, [this](const Json& event) { show(event); });
}

void StatisticsScreen::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("statistics", event, [this] { load(); });
    std::vector<Item> items;
    const auto heading = [&](const std::string& text) {
        Item item { text };
        item.heading = true;
        items.push_back(item);
    };
    const auto row = [&](const std::string& text, const std::string& value) {
        Item item { text };
        item.detail = value;
        items.push_back(item);
    };
    const auto number = [&](const char* name) { return std::to_string(event[name].get<int64_t>()); };

    heading("statistics/overview"_i18n);
    row("statistics/manga"_i18n, number("manga"));
    row("statistics/completed"_i18n, number("completed"));
    row("statistics/time"_i18n, duration(event["milliseconds"]));
    Item note { "statistics/time_note"_i18n };
    note.note = true;
    items.push_back(note);
    heading("statistics/titles"_i18n);
    row("statistics/updated"_i18n, number("updated"));
    row("statistics/started"_i18n, number("started"));
    row("statistics/local"_i18n, number("local"));
    heading("statistics/chapters"_i18n);
    row("statistics/all"_i18n, number("chapters"));
    row("statistics/read"_i18n, number("read"));
    row("statistics/downloaded"_i18n, number("downloaded"));
    // Nobody who doesn't use it has to look at zeros.
    if (event["services"] > 0)
    {
        heading("statistics/tracking"_i18n);
        row("statistics/tracked"_i18n, number("tracked"));
        // Of 10, as on the screen of a manga's tracking.
        const int tenths = event["score"].is_null() ? 0 : static_cast<int>(std::lround(event["score"].get<double>()));
        row("statistics/score"_i18n, tenths == 0 ? "statistics/none"_i18n : std::to_string(tenths / 10) + "." + std::to_string(tenths % 10));
        row("statistics/services"_i18n, number("services"));
    }
    core::log("screen statistics: " + number("manga") + " manga, " + number("read") + " chapters read, " + number("tracked") + " tracked");
    list->set(std::move(items));
    place->showContent();
}
