#include "move.hpp"

#include "../images.hpp"
#include "browse.hpp"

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
        const Json& chosen = manga[index];
        // The list is loaded again when this screen comes back.
        searchEverywhere(requests, chosen["title"], std::make_shared<moving::Plan>(moving::Plan { chosen["id"], this, [](int64_t) {} }));
    };
    return place = new Switcher(list);
}

void MoveListScreen::onContentAvailable()
{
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
        manga = event["library"];
        std::vector<Item> items;
        for (const Json& one : manga)
        {
            Item item { one["title"] };
            if (one["last_read"].is_string())
                item.subtitle = brls::getStr("library/last_read", one["last_read"].get<std::string>());
            item.picture = images::cover(one["id"]);
            items.push_back(item);
        }
        core::log("screen move: " + std::to_string(items.size()) + " manga");
        if (items.empty())
            return place->status()->message("moving/none_left"_i18n, "");
        list->set(std::move(items), true);
        place->showContent();
    });
}
