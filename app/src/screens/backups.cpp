#include "backups.hpp"

#include "main_screen.hpp"

using namespace brls::literals;

static Item row(const std::string& title, const std::string& detail = "", const std::string& subtitle = "")
{
    Item item { title };
    item.subtitle = subtitle;
    item.detail   = detail;
    return item;
}

static Item headingRow(const std::string& text)
{
    Item item { text };
    item.heading = true;
    return item;
}

static Item noteRow(const std::string& text)
{
    Item item { text };
    item.note = true;
    return item;
}

static std::string when(const Json& backup)
{
    const int64_t at = backup["at"];
    return at > 0 ? brls::getStr("backups/when", words::day(at), words::time(at)) : backup["file"].get<std::string>();
}

// The sources whose extension is missing, by name. Gives the row of the first.
static size_t addMissing(std::vector<Item>& items, const Json& missing)
{
    if (missing.empty())
        return items.size();
    items.push_back(headingRow("backups/missing"_i18n));
    items.push_back(noteRow("backups/missing_note"_i18n));
    const size_t first = items.size();
    for (const Json& name : missing)
        items.push_back(row(name));
    return first;
}

BackupsScreen::BackupsScreen()
    : Screen("backups/title"_i18n)
{
}

brls::View* BackupsScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) { Screen::open(new BackupScreen(when(backups[index]), backups[index]["file"])); };
    place          = new Switcher(list);
    return place;
}

void BackupsScreen::onContentAvailable()
{
    button("backups/make"_i18n, brls::BUTTON_X, [this] { make(); });
    load();
}

void BackupsScreen::load()
{
    requests.send({ { "request", "backups" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("backups", event, [this] { load(); });
        backups = event["backups"];
        std::vector<Item> items;
        for (const Json& backup : backups)
        {
            const uint64_t bytes = backup["bytes"];
            items.push_back(row(when(backup), bytes < 1 << 20 ? "" : words::size(bytes), backup["file"]));
        }
        core::log("screen backups: " + std::to_string(items.size()));
        if (items.empty())
            return place->status()->message("backups/empty"_i18n, "backups/empty_hint"_i18n, "backups/make"_i18n, [this] { make(); });
        list->set(std::move(items));
        place->showContent();
    });
}

void BackupsScreen::make()
{
    // Pressed again while one is being made: the core says that it is busy, and that is no reason to stop the first.
    requests.send({ { "request", "make_backup" } }, [this](const Json& event) {
        if (event["event"] == "progress")
            return place->status()->message("backups/making"_i18n, brls::getStr("backups/progress", event["done"].get<int>(), event["total"].get<int>()));
        if (failed(event))
        {
            core::log("backups: not made, " + event.value("error", ""));
            complain(event);
            if (event.value("error", "") == "busy")
                return;
        }
        else
        {
            core::log("backups: made");
            popups::message(words::amount("backups/made", event["manga"]));
        }
        load();
    });
}

BackupScreen::BackupScreen(const std::string& title, std::string file)
    : Screen(title)
    , file(std::move(file))
{
}

brls::View* BackupScreen::content()
{
    list           = new List(List::Rows);
    list->onSelect = [this](size_t index) {
        if (index == 0 && restorable)
            restore();
        else if (index >= missing)
            closeAll([] { MainScreen::go(MainScreen::Extensions); });
    };
    place = new Switcher(list);
    return place;
}

void BackupScreen::onContentAvailable()
{
    load();
}

void BackupScreen::load()
{
    place->status()->loading();
    requests.send({ { "request", "look_in_backup" }, { "file", file } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("backup", event, [this] { load(); });
        std::vector<Item> items { row("backups/restore"_i18n, "", "backups/restore_note"_i18n) };
        items.push_back(row("backups/manga"_i18n, std::to_string(event["manga"].get<int>())));
        std::string categories;
        for (const Json& name : event["categories"])
            categories += (categories.empty() ? "" : ", ") + name.get<std::string>();
        if (!categories.empty())
            items.push_back(row("backups/categories"_i18n, "", categories));
        if (event["app_settings"].get<bool>())
            items.push_back(noteRow("backups/app_settings"_i18n));
        missing = addMissing(items, event["missing"]);
        core::log(fmt::format("screen backup: {} manga, {} extensions missing", event["manga"].get<int>(), event["missing"].size()));
        restorable = true;
        list->set(std::move(items));
        place->showContent();
    });
}

void BackupScreen::restore()
{
    restorable = false;
    place->status()->loading();
    requests.send({ { "request", "restore" }, { "file", file } }, [this](const Json& event) {
        if (event["event"] == "progress")
            return place->status()->message("backups/restoring"_i18n,
                brls::getStr("backups/progress", event["done"].get<int>(), event["total"].get<int>()) + "\n" + "backups/restoring_note"_i18n);
        if (failed(event))
            return place->status()->error("restore", event, [this] { load(); });
        showRestored(event);
    });
}

void BackupScreen::showRestored(const Json& event)
{
    std::vector<Item> items { row("backups/restored"_i18n, std::to_string(event["manga"].get<int>())),
        row("backups/added"_i18n, std::to_string(event["added"].get<int>())) };
    if (!event["failed"].empty())
    {
        items.push_back(headingRow("backups/failed"_i18n));
        for (const Json& title : event["failed"])
            items.push_back(row(title));
    }
    missing = addMissing(items, event["missing"]);
    core::log(fmt::format("restored: {} manga, {} new, {} failed", event["manga"].get<int>(), event["added"].get<int>(), event["failed"].size()));
    list->set(std::move(items));
    place->showContent();
}
