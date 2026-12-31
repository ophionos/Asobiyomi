#include "categories.hpp"

#include <algorithm>

using namespace brls::literals;

CategoriesScreen::CategoriesScreen()
    : Screen("categories/title"_i18n)
{
}

brls::View* CategoriesScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { menu(index); };
    return place = new Switcher(list);
}

void CategoriesScreen::onContentAvailable()
{
    button("categories/add"_i18n, brls::BUTTON_X, [this] { name(""); });
    load();
}

void CategoriesScreen::load(std::optional<size_t> at)
{
    requests.send({ { "request", "categories" } }, [this, at](const Json& event) {
        if (failed(event))
            return place->status()->error("categories", event, [this] { load(); });
        categories = event["categories"];
        std::vector<Item> items;
        for (const Json& category : categories)
        {
            Item item { category["name"] };
            item.detail = words::amount("categories/manga", category["count"]);
            items.push_back(item);
        }
        core::log("screen categories: " + std::to_string(items.size()));
        if (items.empty())
        {
            list->set({});
            return place->status()->message("categories/empty"_i18n, "categories/empty_hint"_i18n, "categories/add"_i18n, [this] { name(""); });
        }
        const size_t last = items.size() - 1;
        list->set(std::move(items), true);
        place->showContent();
        if (at)
            list->focusOn(std::min(*at, last));
    });
}

void CategoriesScreen::name(const std::string& before, const Json& category)
{
    popups::keyboard("categories/name"_i18n, before, [this, category](const std::string& text) {
        const bool fresh = category.is_null();
        if (text.empty() || (!fresh && category["name"] == text))
            return;
        Json request = { { "request", fresh ? "add_category" : "rename_category" }, { "name", text } };
        if (!fresh)
            request["category"] = category["id"];
        requests.send(request, [this, text, category, fresh](const Json& event) {
            if (!failed(event))
                // A new one is the last.
                return load(fresh ? std::optional(categories.size()) : std::nullopt);
            // What was typed stays.
            if (event.value("error", "") == "name_taken" || event.value("error", "") == "name_missing")
                return popups::ask(words::problem(event).title, "categories/change"_i18n, [this, text, category] { name(text, category); });
            complain(event);
        });
    });
}

void CategoriesScreen::move(size_t from, size_t to)
{
    requests.send({ { "request", "move_category" }, { "category", categories[from]["id"] }, { "to", to } }, [this, to](const Json& event) {
        complain(event);
        load(to);
    });
}

void CategoriesScreen::menu(size_t index)
{
    const Json category                 = categories[index];
    const std::string called            = category["name"];
    std::vector<popups::Choice> choices = { { "categories/rename"_i18n, [this, called, category] { name(called, category); } } };
    if (index > 0)
        choices.push_back({ "categories/up"_i18n, [this, index] { move(index, index - 1); } });
    if (index + 1 < categories.size())
        choices.push_back({ "categories/down"_i18n, [this, index] { move(index, index + 1); } });
    choices.push_back({ "categories/remove"_i18n, [this, called, category, index] {
                           popups::ask(brls::getStr("categories/remove_question", called), "categories/remove"_i18n, [this, category, index] {
                               requests.send({ { "request", "remove_category" }, { "category", category["id"] } }, [this, index](const Json& event) {
                                   complain(event);
                                   load(index);
                               });
                           });
                       } });
    popups::menu(called, choices);
}
