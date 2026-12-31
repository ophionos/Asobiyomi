#include "upcoming.hpp"

#include "../images.hpp"
#include "manga.hpp"

using namespace brls::literals;

UpcomingScreen::UpcomingScreen()
    : Screen("new/upcoming"_i18n)
{
}

brls::View* UpcomingScreen::content()
{
    auto* box = new brls::Box(brls::Axis::COLUMN);
    note      = new brls::Label();
    note->setText("new/upcoming_note"_i18n);
    note->setFontSize(18);
    note->setTextColor(brls::Application::getTheme()["asobi/faint"]);
    note->setMargins(16, 44, 4, 44);
    note->setVisibility(brls::Visibility::GONE);
    box->addView(note);
    list           = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t row) { Screen::open(new MangaScreen(manga[row])); };
    place          = new Switcher(list);
    box->addView(place);
    return box;
}

void UpcomingScreen::onContentAvailable()
{
    load();
}

void UpcomingScreen::load()
{
    place->status()->loading();
    requests.send({ { "request", "upcoming" } }, [this](const Json& event) { show(event); });
}

void UpcomingScreen::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("upcoming", event, [this] { load(); });
    std::vector<Item> items;
    int64_t day = 0;
    for (const Json& one : event["upcoming"])
    {
        const int64_t at = one["expected"];
        if (words::dayNumber(at) != day)
        {
            day = words::dayNumber(at);
            Item heading { words::day(at) };
            heading.heading = true;
            items.push_back(heading);
            manga.push_back(0);
        }
        Item item { one["title"] };
        item.subtitle = brls::getStr("new/upcoming_last", words::day(one["last"]));
        item.picture  = images::cover(one["manga"]);
        items.push_back(item);
        manga.push_back(one["manga"]);
    }
    core::log("screen upcoming: " + std::to_string(event["upcoming"].size()));
    if (items.empty())
        return place->status()->message("new/upcoming_empty"_i18n, "new/upcoming_hint"_i18n);
    note->setVisibility(brls::Visibility::VISIBLE);
    list->set(std::move(items));
    place->showContent();
}
