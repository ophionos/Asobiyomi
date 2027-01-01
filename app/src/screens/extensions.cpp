#include "extensions.hpp"

#include <algorithm>

#include "../images.hpp"
#include "../incognito.hpp"
#include "../settings.hpp"
#include "downloads.hpp"
#include "main_screen.hpp"
#include "source.hpp"
#include "source_settings.hpp"
#include "stores.hpp"

using namespace brls::literals;

// Installing goes on when the user opens another tab, which deletes this one.
static std::set<std::string> working;
static ExtensionsTab* tab = nullptr;

ExtensionsTab::ExtensionsTab()
{
    tab  = this;
    list = new List(List::RowsWithIcons);
    list->onSelect = [this](size_t index) { select(index); };
    place = new Switcher(list);
    addView(place);
    button("extensions/search"_i18n, brls::BUTTON_X, [this] { search(); });
    button("extensions/remove"_i18n, brls::BUTTON_Y, [this] { remove(); });
    button("extensions/more"_i18n, brls::BUTTON_BACK, [this] { menu(); });
    load(false);
}

ExtensionsTab::~ExtensionsTab()
{
    if (tab == this)
        tab = nullptr;
}

void ExtensionsTab::refresh()
{
    load(false);
}

void ExtensionsTab::load(bool ask)
{
    if (ask)
        popups::message("extensions/asking"_i18n);
    requests.send({ { "request", "extensions" }, { "refresh", ask } }, [this](const Json& event) { show(event); });
}

void ExtensionsTab::show(const Json& event)
{
    if (failed(event))
        return place->status()->error("extensions", event, [this] { load(false); });
    for (const Json& store : event["failed"])
        popups::message(brls::getStr("extensions/store_failed", store["name"].get<std::string>(), words::problem(store).title));
    all = event["extensions"];
    MainScreen::count();
    rebuild(true);
}

static std::string lower(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(), [](unsigned char c) { return c < 128 ? std::tolower(c) : c; });
    return text;
}

void ExtensionsTab::rebuild(bool stay)
{
    std::vector<Item> items;
    shown.clear();
    const auto part = [&](const std::string& title, std::vector<std::string> states) {
        bool first = true;
        for (size_t i = 0; i < all.size(); i++)
        {
            const Json& e           = all[i];
            const std::string state = e["state"], name = e["name"];
            if (std::find(states.begin(), states.end(), state) == states.end())
                continue;
            if (!query.empty() && lower(name).find(lower(query)) == std::string::npos)
                continue;
            const std::string language = e.value("language", "all");
            const bool offered         = state == "available" || state == "too_old";
            const bool adult           = e.value("adult", false);
            if (offered && (!settings::showsLanguage(language) || (adult && !settings::get("adult", true).get<bool>())))
                continue;
            if (std::exchange(first, false))
            {
                Item heading { title };
                heading.heading = true;
                items.push_back(heading);
                shown.push_back(-1);
            }
            Item item { name };
            if (state == "untrusted")
                item.subtitle = "extensions/file"_i18n;
            else
            {
                const std::string version = e.value("version", "");
                item.subtitle = brls::getStr(adult ? "extensions/facts_adult" : "extensions/facts", words::language(language), version);
                item.picture  = images::icon(e["package"]);
            }
            if (working.count(e.value("package", name)))
                item.detail = "extensions/working"_i18n;
            else if (state == "update")
                item.detail = brls::getStr("extensions/update_to", e.value("new_version", ""));
            else if (state == "too_old")
                item.detail = "extensions/too_old"_i18n;
            else if (state == "installed" && incognito::of(e.value("package", "")))
                item.detail = "extensions/is_incognito"_i18n;
            item.dim = state == "too_old";
            items.push_back(item);
            shown.push_back(static_cast<int>(i));
        }
    };
    part("extensions/updates"_i18n, { "update" });
    part("extensions/untrusted"_i18n, { "untrusted" });
    part("extensions/installed"_i18n, { "installed" });
    part("extensions/available"_i18n, { "available", "too_old" });
    core::log("screen extensions: " + std::to_string(items.size()) + " rows, " + std::to_string(all.size()) + " extensions");
    if (!items.empty())
    {
        stay ? list->change(std::move(items)) : list->set(std::move(items));
        return place->showContent();
    }
    list->set({});
    if (!query.empty())
        place->status()->message(brls::getStr("library/nothing_found", query), "", "library/show_all"_i18n, [this] {
            query.clear();
            rebuild(false);
        });
    else if (!all.empty())
        place->status()->message("extensions/other_languages"_i18n, "", "browse/languages"_i18n,
            [this] { chooseLanguages(requests, [this] { rebuild(false); }); });
    else
        place->status()->message("extensions/empty"_i18n, "extensions/empty_hint"_i18n, "extensions/stores"_i18n,
            [] { Screen::open(new StoresScreen()); });
}

void deleteCookies(const std::string& question, const Json& package)
{
    popups::ask(question, "hints/delete"_i18n, [package] {
        Json request = { { "request", "delete_cookies" } };
        if (package.is_string())
            request["package"] = package;
        core::lasting().send(request, [](const Json& event) {
            failed(event) ? complain(event) : popups::message(event["count"] == 0 ? "extensions/no_cookies"_i18n : "extensions/cookies_deleted"_i18n);
        });
    });
}

void ExtensionsTab::select(size_t index)
{
    const Json e            = all[shown[index]];
    const std::string state = e["state"];
    if (working.count(e.value("package", "")))
        return;
    if (state == "available" || state == "update")
        return install(e);
    if (state == "too_old")
        return popups::inform("extensions/too_old_hint"_i18n);
    if (state == "untrusted")
        return popups::ask(brls::getStr("extensions/trust_question", e["file"].get<std::string>()), "extensions/trust"_i18n, [this, e] {
            requests.send({ { "request", "trust" }, { "file", e["file"] } }, [this](const Json& event) {
                if (failed(event))
                    popups::inform(words::problem(event).title);
                load(false);
            });
        });
    // Installed: what it brings.
    requests.send({ { "request", "sources" } }, [e](const Json& event) {
        if (failed(event))
            return complain(event);
        std::vector<popups::Choice> choices;
        // Many languages at once: only those that are shown. One of the nine is for local files.
        for (const Json& source : event["sources"])
        {
            if (source["package"] != e["package"] || (event["sources"].size() > 9 && !settings::showsLanguage(source["language"])))
                continue;
            const std::string name = brls::getStr("extensions/source", source["name"].get<std::string>(), words::language(source["language"]));
            choices.push_back({ name, [source] { Screen::open(new SourceScreen(source)); } });
            if (source.value("configurable", false))
                choices.push_back({ brls::getStr("extensions/settings_of", name), [source] { Screen::open(new SourceSettingsScreen(source)); } });
        }
        const bool on = incognito::of(e["package"]);
        choices.push_back({ on ? "extensions/incognito_off"_i18n : "extensions/incognito_on"_i18n, [e, on] {
                               incognito::set(e["package"], !on);
                               popups::message(brls::getStr(on ? "extensions/incognito_ended" : "extensions/incognito_begun", e["name"].get<std::string>()));
                               MainScreen::refreshTab();
                           } });
        choices.push_back({ "extensions/delete_cookies"_i18n, [e] {
                               deleteCookies(brls::getStr("extensions/delete_cookies_question", e["name"].get<std::string>()), e["package"]);
                           } });
        popups::menu(e["name"], choices);
    });
}

void ExtensionsTab::install(const Json& e)
{
    const std::string package = e["package"], name = e["name"];
    working.insert(package);
    rebuild(true);
    core::lasting().send({ { "request", "install" }, { "package", package }, { "store", e["store"] } }, [package, name](const Json& event) {
        working.erase(package);
        if (failed(event))
        {
            const words::Problem problem = words::problem(event);
            core::log("not installed: " + package + " " + event.value("error", "") + " " + problem.detail);
            const std::string text = brls::getStr("extensions/not_installed", name, problem.title);
            // Not in the middle of reading.
            tab && isInFront(tab->getParentActivity()) ? popups::inform(text) : popups::message(text);
        }
        else
            popups::message(brls::getStr("extensions/is_installed", name));
        MainScreen::refreshTab();
    });
}

void ExtensionsTab::updateAll()
{
    const Json before = all;
    for (const Json& e : before)
        if (e["state"] == "update" && !working.count(e["package"]))
            install(e);
}

void ExtensionsTab::remove()
{
    const auto index = list->current();
    if (!index)
        return;
    const Json e            = all[shown[*index]];
    const std::string state = e["state"];
    if (state != "installed" && state != "update")
        return;
    popups::ask(brls::getStr("extensions/remove_question", e["name"].get<std::string>()), "extensions/remove"_i18n, [this, e] {
        requests.send({ { "request", "remove_extension" }, { "package", e["package"] } }, [this](const Json& event) {
            complain(event);
            load(false);
        });
    });
}

void ExtensionsTab::search()
{
    popups::keyboard("extensions/search"_i18n, query, [this](const std::string& text) {
        query = text;
        rebuild(false);
    });
}

void ExtensionsTab::menu()
{
    std::vector<popups::Choice> choices = { DownloadsScreen::entry() };
    if (std::any_of(all.begin(), all.end(), [](const Json& e) { return e["state"] == "update"; }))
        choices.push_back({ "extensions/update_all"_i18n, [this] { updateAll(); } });
    choices.push_back({ "extensions/refresh"_i18n, [this] { load(true); } });
    choices.push_back({ "browse/languages"_i18n, [this] { chooseLanguages(requests, [this] { rebuild(false); }); } });
    choices.push_back({ "extensions/stores"_i18n, [] { Screen::open(new StoresScreen()); } });
    popups::menu("extensions/more"_i18n, choices);
}
