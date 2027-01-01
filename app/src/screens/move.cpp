#include "move.hpp"

#include <algorithm>
#include <set>

#include "../images.hpp"
#include "browse.hpp"
#include "matches.hpp"

using namespace brls::literals;

MoveSourcesScreen::MoveSourcesScreen()
    : Screen("moving/choose_source"_i18n)
{
}

brls::View* MoveSourcesScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { Screen::open(new MoveListScreen(sources[index])); };
    return place = new Switcher(list);
}

void MoveSourcesScreen::onContentAvailable()
{
    load();
}

void MoveSourcesScreen::onResume()
{
    load();
}

void MoveSourcesScreen::load()
{
    requests.send({ { "request", "library_sources" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("move", event, [this] { load(); });
        sources = words::sources(event);
        std::vector<Item> items;
        for (const Json& source : sources)
        {
            Item item { source["name"] };
            item.subtitle = words::language(source["language"]);
            item.detail   = words::amount("moving/count", source["count"]);
            if (!source["installed"].get<bool>())
                item.detail = brls::getStr("manga/chapter_facts", "moving/gone"_i18n, item.detail);
            items.push_back(item);
        }
        core::log("screen move: " + std::to_string(items.size()) + " sources");
        if (items.empty())
            return place->status()->message("moving/none"_i18n, "");
        list->set(std::move(items), true);
        place->showContent();
    });
}

MoveListScreen::MoveListScreen(const Json& source)
    : Screen(source["name"])
    , source(source)
{
}

brls::View* MoveListScreen::content()
{
    list           = new List(List::RowsWithCovers);
    list->onSelect = [this](size_t index) {
        if (choosing)
            return pick(index);
        const Json& chosen = manga[index];
        // The list is loaded again when this screen comes back.
        searchEverywhere(requests, chosen["title"], std::make_shared<moving::Plan>(moving::Plan { chosen["id"], this, [](int64_t) {} }));
    };
    return place = new Switcher(list);
}

void MoveListScreen::onContentAvailable()
{
    button("moving/find_all"_i18n, brls::BUTTON_X, [this] { find(); });
    button("manga/choose_several"_i18n, brls::BUTTON_Y, [this] { choose(true); });
    load();
}

void MoveListScreen::onResume()
{
    load();
}

void MoveListScreen::load()
{
    requests.send({ { "request", "library" }, { "source", source["id"] }, { "sort", "title" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("move", event, [this] { load(); });
        std::set<int64_t> chosen;
        for (size_t i = 0; i < items.size(); i++)
            if (items[i].chosen)
                chosen.insert(manga[i]["id"].get<int64_t>());
        manga = event["library"];
        items.clear();
        for (const Json& one : manga)
        {
            Item item { one["title"] };
            if (one["last_read"].is_string())
                item.subtitle = brls::getStr("library/last_read", one["last_read"].get<std::string>());
            item.picture = images::cover(one["id"]);
            item.chosen  = chosen.count(one["id"].get<int64_t>()) != 0;
            items.push_back(item);
        }
        core::log("screen move: " + std::to_string(items.size()) + " manga");
        // They have moved.
        if (!chosen.empty() && std::none_of(items.begin(), items.end(), [](const Item& item) { return item.chosen; }))
            choose(false);
        sayTitle();
        if (items.empty())
            return place->status()->message("moving/none_left"_i18n, "");
        list->set(items, true);
        place->showContent();
    });
}

void MoveListScreen::choose(bool on)
{
    if (on == choosing || (on && items.empty()))
        return;
    choosing = on;
    core::log(on ? "choosing manga" : "chose manga");
    if (on)
    {
        // On the list, so that they come before those of the screen.
        const auto button = [this](const std::string& label, brls::ControllerButton which, std::function<void()> run) {
            whileChoosing.push_back(list->registerAction(label, which, [this, run](brls::View*) {
                if (choosing)
                    run();
                return true;
            }));
        };
        button("manga/choose_all"_i18n, brls::BUTTON_X, [this] { pickAll(false); });
        button("moving/find"_i18n, brls::BUTTON_Y, [this] { find(); });
        button("library/choose_others"_i18n, brls::BUTTON_BACK, [this] { pickAll(true); });
        button("manga/choose_none"_i18n, brls::BUTTON_B, [this] { choose(false); });
        brls::Application::getGlobalHintsUpdateEvent()->fire();
        if (const auto at = list->current())
            pick(*at);
        return sayTitle();
    }
    for (Item& item : items)
        item.chosen = false;
    if (!items.empty())
        list->change(items);
    sayTitle();
    // Later: one of them may be running right now.
    brls::sync([this, there = std::weak_ptr<bool>(alive), actions = std::exchange(whileChoosing, {})] {
        if (there.expired())
            return;
        for (const auto action : actions)
            list->unregisterAction(action);
        brls::Application::getGlobalHintsUpdateEvent()->fire();
    });
}

void MoveListScreen::pick(size_t index)
{
    items[index].chosen = !items[index].chosen;
    list->change(index, items[index]);
    sayTitle();
}

void MoveListScreen::pickAll(bool around)
{
    for (Item& item : items)
        item.chosen = !around || !item.chosen;
    list->change(items);
    sayTitle();
}

void MoveListScreen::sayTitle()
{
    const auto count = std::count_if(items.begin(), items.end(), [](const Item& item) { return item.chosen; });
    frame->setTitle(choosing ? words::amount("library/chosen", count) : title);
}

void MoveListScreen::find()
{
    std::vector<Leaving> chosen;
    for (size_t i = 0; i < items.size(); i++)
        if (!choosing || items[i].chosen)
            chosen.push_back({ manga[i]["id"], manga[i]["title"] });
    if (chosen.empty())
        return choosing ? popups::message("library/choose_manga"_i18n) : void();
    findMatches(requests, std::move(chosen), source);
}
