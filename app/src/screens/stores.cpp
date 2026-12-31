#include "stores.hpp"

using namespace brls::literals;

StoresScreen::StoresScreen()
    : Screen("stores/title"_i18n)
{
}

brls::View* StoresScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { remove(index); };
    place          = new Switcher(list);
    return place;
}

void StoresScreen::onContentAvailable()
{
    button("stores/add"_i18n, brls::BUTTON_X, [this] { add("https://"); });
    load();
}

void StoresScreen::load()
{
    requests.send({ { "request", "stores" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("stores", event, [this] { load(); });
        stores = event["stores"];
        std::vector<Item> items;
        for (const Json& store : stores)
        {
            Item item { store["name"] };
            item.subtitle = store["url"];
            items.push_back(item);
        }
        core::log("screen stores: " + std::to_string(items.size()));
        if (items.empty())
            return place->status()->message("stores/empty"_i18n, "stores/empty_hint"_i18n, "stores/add"_i18n, [this] { add("https://"); });
        list->set(std::move(items));
        place->showContent();
    });
}

void StoresScreen::add(const std::string& before)
{
    popups::keyboard("stores/address"_i18n, before, [this](const std::string& url) {
        if (url.empty() || url == "https://")
            return;
        place->status()->loading();
        requests.send({ { "request", "add_store" }, { "url", url } }, [this, url](const Json& event) {
            if (failed(event))
            {
                const words::Problem problem = words::problem(event);
                core::log("stores: not added, " + event.value("error", "") + " " + problem.detail);
                // The address is long to type: it stays.
                return place->status()->message(problem.title, url, "stores/change"_i18n, [this, url] { add(url); });
            }
            popups::message(brls::getStr("stores/added", event["name"].get<std::string>()));
            load();
        });
    });
}

void StoresScreen::remove(size_t index)
{
    const Json store = stores[index];
    popups::menu(store["name"], { { "stores/remove"_i18n, [this, store] {
                                       requests.send({ { "request", "remove_store" }, { "url", store["url"] } }, [this](const Json& event) {
                                           complain(event);
                                           load();
                                       });
                                   } } });
}
