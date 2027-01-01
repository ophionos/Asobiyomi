#include "settings_tab.hpp"

#include <algorithm>
#include <chrono>
#include <fstream>
#include <iterator>

#include "../incognito.hpp"
#include "../language.hpp"
#include "../look.hpp"
#include "../settings.hpp"
#include "../ui/categories.hpp"
#include "app_update.hpp"
#include "backups.hpp"
#include "categories.hpp"
#include "diagnostics.hpp"
#include "downloads.hpp"
#include "extensions.hpp"
#include "main_screen.hpp"
#include "source.hpp"
#include "stores.hpp"
#include "tracking.hpp"
#include "web_page.hpp"
#include "ui/TextFit.hpp"
#include "../ui/touch_zones.hpp"

using namespace brls::literals;

static std::string readAll(const std::string& file)
{
    std::ifstream in(file);
    return { std::istreambuf_iterator<char>(in), {} };
}

// A long text, such as the licences.
class TextScreen : public Screen
{
  public:
    TextScreen(const std::string& title, std::string text)
        : Screen(title)
        , all(std::move(text))
    {
    }
    brls::View* content() override
    {
        brls::Box* box;
        brls::ScrollingFrame* scroll = column(box);
        paragraphs(box, all);
        return scroll;
    }

  private:
    std::string all;
};

// The notices of the libraries, one row each. tools/notices.py writes the file.
class NoticesScreen : public Screen
{
  public:
    NoticesScreen()
        : Screen("settings/notices"_i18n)
    {
    }
    brls::View* content() override
    {
        const std::string all = readAll(BRLS_ASSET("notices.txt"));
        std::vector<Item> items;
        for (size_t from = 0; from < all.size();)
        {
            const size_t end = std::min(all.find('\f', from), all.size());
            sections.push_back(all.substr(from, end - from));
            items.push_back({ .title = sections.back().substr(0, sections.back().find('\n')) });
            from = end + 1;
        }
        auto* list = new List(List::Rows);
        list->set(std::move(items));
        list->onSelect = [this](size_t i) { Screen::open(new TextScreen("settings/notices"_i18n, sections[i])); };
        core::log("screen notices: " + std::to_string(sections.size()));
        return list;
    }

  private:
    std::vector<std::string> sections;
};

// A setting with several values, stored as the number of the one chosen.
static brls::View* choice(const std::string& key, const std::vector<std::string>& values, int otherwise)
{
    std::vector<std::string> labels;
    for (const std::string& value : values)
        labels.push_back(brls::getStr("settings/" + key + "/" + value));
    auto* cell = new brls::SelectorCell();
    cell->init(brls::getStr("settings/" + key + "/title"), labels, std::clamp(settings::get(key, otherwise).get<int>(), 0, static_cast<int>(values.size()) - 1),
        [key](int which) { settings::set(key, which); });
    cell->setMinHeight(72);
    return cell;
}

static brls::View* toggle(const std::string& key, bool otherwise, std::function<void(bool)> changed = [](bool) {})
{
    auto* cell = new brls::BooleanCell();
    cell->init(brls::getStr("settings/" + key), settings::get(key, otherwise), [key, changed](bool on) {
        settings::set(key, on);
        changed(on);
    });
    cell->setMinHeight(72);
    return cell;
}

// A setting that is one of several numbers.
static brls::View* number(const std::string& key, const std::vector<int>& numbers, int otherwise, std::function<std::string(int)> label,
    std::function<void()> changed = [] {})
{
    std::vector<std::string> labels;
    for (const int one : numbers)
        labels.push_back(label(one));
    auto now = std::find(numbers.begin(), numbers.end(), settings::get(key, otherwise).get<int>());
    if (now == numbers.end())
        now = std::find(numbers.begin(), numbers.end(), otherwise);
    auto* cell = new brls::SelectorCell();
    cell->init(brls::getStr("settings/" + key), labels, now - numbers.begin(), [key, numbers, changed](int which) {
        settings::set(key, numbers[which]);
        changed();
    });
    cell->setMinHeight(72);
    return cell;
}

static brls::Label* note(const std::string& text)
{
    auto* note = new brls::Label();
    note->setText(text);
    note->setFontSize(18);
    note->setTextColor(brls::Application::getTheme()["asobi/faint"]);
    note->setMargins(16, 16, 0, 16);
    return note;
}

static std::string megabytes(int count)
{
    return words::size(static_cast<uint64_t>(count) << 20);
}

// Which categories an update asks for, and of which its new chapters are downloaded (crates/asobi-core/src/categories.rs). Each is two
// lists: `_only` and `_not`.
static constexpr const char *UPDATE = "update", *NEW = "downloads_new";
// The categories whose downloads are never deleted by themselves.
static constexpr const char* SPARED = "downloads_remove_not";

// The first screen is made anew in the other colors, and then this page.
brls::View* SettingsPage::lookCell()
{
    std::vector<std::string> names;
    for (const char* name : { "console", "light", "dark", "black" })
        names.push_back(brls::getStr("settings/look/" + std::string(name)));
    const int now = std::clamp(settings::get("look", 0).get<int>(), 0, 3);
    return cell("settings/look/title"_i18n, names[now], [names, now] {
        popups::choose("settings/look/title"_i18n, names, now, [now](int which) {
            if (which == now)
                return;
            settings::set("look", which);
            // Later: this belongs to what will be deleted.
            brls::sync([which] {
                ::look::use(which);
                closeAll([] {
                    MainScreen::rebuild(MainScreen::Settings);
                    Screen::open(new SettingsPage(Appearance));
                });
            });
        });
    });
}

// At each start, or when the last check is so old. Two settings, because the first one is older.
brls::View* SettingsPage::whenToCheck()
{
    static const std::vector<int> hours = { 0, 0, 6, 12, 24, 48, 168 };
    std::vector<std::string> labels     = { "settings/update_when/never"_i18n, "settings/update_when/start"_i18n };
    for (size_t i = 2; i < hours.size(); i++)
        labels.push_back(brls::getStr("settings/update_when/" + std::to_string(hours[i])));
    const auto every = std::find(hours.begin() + 2, hours.end(), settings::get("update_hours", 0).get<int>());
    const int now    = every != hours.end() ? int(every - hours.begin()) : settings::get("update_at_start", false).get<bool>() ? 1 : 0;
    auto* cell       = new brls::SelectorCell();
    cell->init("settings/update_when/title"_i18n, labels, now, [](int which) {
        settings::set("update_at_start", which == 1);
        settings::set("update_hours", hours[which]);
    });
    cell->setMinHeight(72);
    return cell;
}

// Never, at once, or all but the last few. Two settings, because the first one is older.
static brls::View* whenToDelete()
{
    std::vector<std::string> labels = { "settings/downloads_remove_read/never"_i18n, "settings/downloads_remove_read/at_once"_i18n };
    for (int kept = 1; kept <= 4; kept++)
        labels.push_back(words::amount("settings/downloads_remove_read/keep", kept));
    const int now = settings::get("downloads_remove_read", false).get<bool>() ? 1 + std::clamp(settings::get("downloads_keep_read", 0).get<int>(), 0, 4) : 0;
    auto* cell    = new brls::SelectorCell();
    cell->init("settings/downloads_remove_read/title"_i18n, labels, now, [](int which) {
        settings::set("downloads_keep_read", std::max(which - 1, 0));
        settings::set("downloads_remove_read", which > 0);
    });
    cell->setMinHeight(72);
    return cell;
}

// Which manga a check leaves out (crates/asobi-core/src/updates.rs). The first one is stored the other way round: whether they are
// checked as well.
static const std::vector<std::string> SKIPPED = { "finished", "unread", "unstarted", "early" };

static std::vector<bool> skippedNow()
{
    std::vector<bool> on = { !settings::get("update_finished", false).get<bool>() };
    for (size_t i = 1; i < SKIPPED.size(); i++)
        on.push_back(settings::get("update_skip_" + SKIPPED[i], false).get<bool>());
    return on;
}

// As much as fits beside a row's title.
static std::string fitted(const std::string& text)
{
    return snx::ui::fitLines(text, 400, brls::Application::getDefaultFont(), 20, 1, 1).text;
}

void SettingsPage::saySkipped()
{
    const std::vector<bool> on = skippedNow();
    std::string names;
    for (size_t i = 0; i < SKIPPED.size(); i++)
        if (on[i])
            names += (names.empty() ? "" : ", ") + brls::getStr("settings/update_skip/" + SKIPPED[i]);
    skipped->setDetailText(names.empty() ? "settings/update_skip/nothing"_i18n : fitted(names));
}

void SettingsPage::chooseSkipped()
{
    std::vector<std::string> names;
    for (const std::string& name : SKIPPED)
        names.push_back(brls::getStr("settings/update_skip/" + name));
    popups::chooseMany("settings/update_skip/title"_i18n, names, skippedNow(), [this](const std::vector<bool>& on) {
        settings::set("update_finished", !on[0]);
        for (size_t i = 1; i < SKIPPED.size(); i++)
            settings::set("update_skip_" + SKIPPED[i], bool(on[i]));
        saySkipped();
    });
}

// The language of the app's own texts. Nothing as long as there is only one.
static brls::View* languageCell()
{
    std::vector<std::string> codes = language::all(), names;
    // The made-up one is for tests, and chosen from outside.
    codes.erase(std::remove(codes.begin(), codes.end(), "qps"), codes.end());
    if (codes.size() < 2)
        return nullptr;
    std::vector<std::pair<std::string, std::string>> named;
    for (const std::string& code : codes)
        named.emplace_back(language::nameOf(code), code);
    std::sort(named.begin(), named.end());
    names = { "settings/app_language/console"_i18n };
    codes = { "" };
    for (const auto& [name, code] : named)
    {
        names.push_back(name);
        codes.push_back(code);
    }
    const auto now = std::find(codes.begin(), codes.end(), settings::get("app_language", "").get<std::string>());
    auto* cell     = new brls::SelectorCell();
    cell->init("settings/app_language/title"_i18n, names, now == codes.end() ? 0 : int(now - codes.begin()), [codes](int which) {
        settings::set("app_language", codes[which]);
        popups::message("settings/app_language/later"_i18n);
    });
    cell->setMinHeight(72);
    return cell;
}

static const char* const TITLES[] = { "settings/appearance", "settings/reader", "settings/library", "downloads/title", "settings/sources", "tracking/title",
    "settings/backups", "settings/privacy_storage", "settings/network", "settings/about", "settings/developer" };
static const char* const ABOUT[] = { "appearance", "reader", "library", "downloads", "sources", "tracking", "backups", "privacy_storage", "network", "about", "developer" };

SettingsTab::SettingsTab()
{
    brls::Box* box;
    addView(column(box));
    for (int i = SettingsPage::Appearance; i <= SettingsPage::Developer; i++)
    {
        const auto section = static_cast<SettingsPage::Section>(i);
        auto* row          = cell(brls::getStr(TITLES[i]), brls::getStr("settings/about_" + std::string(ABOUT[i])), [section] {
            // It is a page of its own already.
            section == SettingsPage::Tracking ? Screen::open(new AccountsScreen()) : Screen::open(new SettingsPage(section));
        });
        row->setDetailTextColor(brls::Application::getTheme()["asobi/faint"]);
        box->addView(row);
    }
    core::log("screen settings");
}

SettingsPage::SettingsPage(Section section)
    : Screen(brls::getStr(TITLES[section]))
    , section(section)
{
}

brls::View* SettingsPage::content()
{
    brls::View* scroll = column(box);
    switch (section)
    {
        case Appearance:
            appearance();
            break;
        case Reader:
            reader();
            break;
        case Library:
            library();
            break;
        case Downloads:
            downloads();
            break;
        case Sources:
            sources();
            break;
        case Backups:
            backups();
            break;
        case Privacy:
            privacy();
            break;
        case Developer:
            developer();
            break;
        case Network:
            network();
            break;
        default:
            about();
    }
    return scroll;
}

void SettingsPage::onContentAvailable()
{
    onResume();
    core::log("screen settings page: " + std::string(ABOUT[section]));
}

void SettingsPage::onResume()
{
    if (section == Library || section == Downloads)
        sortCategories();
    space();
}

void SettingsPage::appearance()
{
    box->addView(lookCell());
    if (brls::View* cell = languageCell())
        box->addView(cell);
    std::vector<int> forms;
    for (int i = 0; i < words::DATE_FORMS; i++)
        forms.push_back(i);
    const int64_t now = std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch()).count();
    // Each as today's date.
    box->addView(number("date_format", forms, 0, [now](int form) {
        return form == 0 ? brls::getStr("settings/date_by_language", words::date(now, form)) : words::date(now, form);
    }));
    box->addView(toggle("dates_by_name", true));
}

void SettingsPage::reader()
{
    box->addView(heading("settings/pages"_i18n));
    box->addView(choice("reader_direction", { "left_to_right", "right_to_left", "vertical", "vertical_gaps" }, 1));
    box->addView(choice("reader_fit", { "screen", "width", "height", "original" }, 0));
    box->addView(toggle("reader_two_pages", false));
    box->addView(toggle("reader_crop", false));
    box->addView(choice("reader_split", { "portrait", "always", "never", "turn_left", "turn_right", "enlarge" }, 0));
    box->addView(choice("reader_start", { "direction", "left", "right", "middle" }, 0));
    box->addView(choice("reader_zoom_on_turn", { "reset", "keep" }, 0));
    box->addView(choice("reader_background", { "black", "gray", "white" }, 0));
    box->addView(toggle("reader_page_number", true));
    box->addView(heading("settings/reader_direction/vertical"_i18n));
    box->addView(toggle("reader_auto_strip", true));
    box->addView(choice("reader_strip_width", { "half", "three_quarters", "full" }, 0));
    box->addView(toggle("reader_strip_crop", false));
    box->addView(heading("settings/colors"_i18n));
    const auto percent = [](int p) { return p == 0 ? "hints/off"_i18n : brls::getStr("reader/percent", p); };
    box->addView(number("reader_dim", { 0, 20, 40, 60, 80 }, 0, percent));
    box->addView(choice("reader_tint", { "none", "warm", "red", "green", "blue" }, 0));
    box->addView(number("reader_tint_strength", { 25, 50, 75, 100 }, 50, percent));
    box->addView(toggle("reader_gray", false));
    box->addView(toggle("reader_inverted", false));
    box->addView(heading("settings/reader_touch/title"_i18n));
    for (const bool strip : { false, true })
    {
        auto* row = cell(strip ? "settings/reader_strip_touch"_i18n : "settings/reader_touch/title"_i18n, touch_zones::name(touch_zones::chosen(strip)), nullptr);
        row->registerClickAction([row, strip](brls::View*) {
            touch_zones::choose(strip, [row, strip] { row->setDetailText(touch_zones::name(touch_zones::chosen(strip))); });
            return true;
        });
        box->addView(row);
    }
    box->addView(heading("settings/chapters"_i18n));
    box->addView(toggle("reader_between", true));
    box->addView(toggle("skip_read", false));
    box->addView(toggle("skip_hidden", true));
    box->addView(toggle("read_copies", false));
    box->addView(heading("reader/all_manga"_i18n));
    box->addView(cell("settings/reader_reset"_i18n, "", [this] {
        popups::ask("settings/reader_reset_question"_i18n, "settings/reader_reset_yes"_i18n, [this] {
            requests.send({ { "request", "reset_reading" } },
                [](const Json& event) { failed(event) ? complain(event) : popups::message("settings/reader_reset_done"_i18n); });
        });
    }));
}

void SettingsPage::library()
{
    box->addView(heading("settings/new_chapters"_i18n));
    box->addView(whenToCheck());
    box->addView(skipped = cell("settings/update_skip/title"_i18n, "", [this] { chooseSkipped(); }));
    saySkipped();
    box->addView(checked = cell("categories/checked"_i18n, "", [this] { chooseWhich("categories/checked"_i18n, UPDATE); }));
    box->addView(heading("categories/title"_i18n));
    box->addView(categories = cell("categories/title"_i18n, "", [] { Screen::open(new CategoriesScreen()); }));
    box->addView(forNew = cell("categories/for_new"_i18n, "", [this] { chooseForNew(); }));
    box->addView(numbers = toggle("category_numbers", false));
    // Each starts with the order that all had until now.
    box->addView(orders = toggle("category_sort", false, [this](bool on) {
        if (on)
            requests.send({ { "request", "sort_categories" } }, [](const Json& event) { complain(event); });
    }));
    for (brls::View* row : { static_cast<brls::View*>(forNew), static_cast<brls::View*>(checked), numbers, orders })
        row->setVisibility(brls::Visibility::GONE);
    box->addView(heading("settings/chapter_lists"_i18n));
    box->addView(toggle("hide_missing", false));
}

void SettingsPage::downloads()
{
    box->addView(fetchedSize = cell("downloads/title"_i18n, "", [] { Screen::open(new DownloadsScreen()); }));
    auto* only = new brls::BooleanCell();
    only->init("settings/downloaded_only"_i18n, settings::downloadedOnly(), [](bool on) { MainScreen::showOnlyDownloaded(on); });
    only->setMinHeight(72);
    box->addView(only);
    box->addView(number("downloads_megabytes", { 1000, 2000, 5000, 10000, 20000, 50000 }, 5000, megabytes));
    box->addView(number("downloads_ahead", { 0, 1, 2, 3, 5, 10 }, 0,
        [](int count) { return count == 0 ? "hints/off"_i18n : words::amount("manga/chapters", count); }));
    box->addView(toggle("downloads_new", false));
    box->addView(fetched = cell("categories/fetched"_i18n, "", [this] { chooseWhich("categories/fetched"_i18n, NEW); }));
    fetched->setVisibility(brls::Visibility::GONE);
    box->addView(toggle("downloads_new_unread", false));
    box->addView(whenToDelete());
    box->addView(toggle("downloads_remove_marked", false));
    box->addView(spared = cell("categories/spared"_i18n, "", [this] { chooseSpared(); }));
    spared->setVisibility(brls::Visibility::GONE);
}

void SettingsPage::sources()
{
    box->addView(cell("stores/title"_i18n, "", [] { Screen::open(new StoresScreen()); }));
    box->addView(cell("browse/languages"_i18n, "", [this] { chooseLanguages(requests, [] {}); }));
    box->addView(toggle("adult", true));
    box->addView(toggle("hide_in_library", false));
}

void SettingsPage::backups()
{
    box->addView(cell("backups/open"_i18n, "", [] { Screen::open(new BackupsScreen()); }));
    box->addView(number("backup_hours", { 0, 6, 12, 24, 48, 168 }, 12, [](int hours) { return brls::getStr("settings/backup_every/" + std::to_string(hours)); }));
    box->addView(lastBackup = note(""));
}

void SettingsPage::privacy()
{
    auto* hidden = new brls::BooleanCell();
    hidden->init("settings/incognito"_i18n, incognito::on(), [](bool on) {
        incognito::set(on);
        MainScreen::sayIncognito();
    });
    hidden->setMinHeight(72);
    box->addView(hidden);
    box->addView(note("settings/incognito_note"_i18n));
    box->addView(heading("settings/storage"_i18n));
    box->addView(number("card_megabytes", { 500, 1000, 2000, 5000 }, 1000, megabytes, [this] { space(); }));
    box->addView(used = cell("settings/cache"_i18n, "", [this] {
        popups::ask("settings/clear_question"_i18n, "settings/clear"_i18n, [this] {
            requests.send({ { "request", "clear_cache" } }, [this](const Json& event) {
                complain(event);
                space();
            });
        });
    }));
    box->addView(cell("settings/delete_cookies"_i18n, "", [] { deleteCookies("settings/delete_cookies_question"_i18n); }));
}

void SettingsPage::network()
{
    // In the order of `name_service` in crates/asobi-core/src/network.rs.
    box->addView(choice("dns", { "off", "cloudflare", "google", "controld" }, 0));
    brls::Label* about = note("settings/dns_note"_i18n);
    // The frame around the next row would cover its last line.
    about->setMarginBottom(20);
    box->addView(about);
    box->addView(agent = cell("settings/user_agent/title"_i18n, "", [this] { chooseAgent(); }));
    box->addView(note("settings/user_agent/note"_i18n));
    requests.send({ { "request", "user_agent" } }, [this](const Json& event) { sayAgent(event); });
}

void SettingsPage::sayAgent(const Json& event)
{
    if (failed(event))
        return complain(event);
    agentText = event["text"];
    ownAgent  = event["own"];
    agent->setDetailText(ownAgent ? fitted(agentText) : "settings/user_agent/default"_i18n);
    core::log("user agent: " + std::string(ownAgent ? "chosen" : "ours"));
}

// The core checks what was typed, and keeps the one before if it is no good.
void SettingsPage::chooseAgent()
{
    const auto send = [this](const char* what, const Json& value) {
        requests.send({ { "request", "user_agent" }, { what, value } }, [this](const Json& event) { sayAgent(event); });
    };
    const auto change = [this, send] {
        popups::keyboard("settings/user_agent/title"_i18n, agentText, [send](const std::string& typed) { send("text", typed); });
    };
    if (!ownAgent)
        return change();
    popups::menu("settings/user_agent/title"_i18n,
        { { "settings/user_agent/change"_i18n, change }, { "settings/user_agent/reset"_i18n, [send] { send("reset", true); } } });
}

void SettingsPage::about()
{
    auto* version = cell("settings/version"_i18n, "", nullptr);
    box->addView(version);
    requests.send({ { "request", "ping" } }, [version](const Json& event) { version->setDetailText(event.value("version", "")); });
    box->addView(cell("app_update/title"_i18n, "", [] { Screen::open(new AppUpdateScreen()); }));
    box->addView(cell("settings/licences"_i18n, "", [] { Screen::open(new TextScreen("settings/licences"_i18n, readAll(BRLS_ASSET("licences.txt")))); }));
    box->addView(cell("settings/notices"_i18n, "", [] { Screen::open(new NoticesScreen()); }));
    box->addView(note("settings/note"_i18n));
}

// What isn't ready for everyone, and what helps to find faults.
void SettingsPage::developer()
{
    box->addView(toggle(web::SETTING, false));
    box->addView(note("settings/browser_note"_i18n));
    box->addView(heading("settings/tests"_i18n));
    box->addView(cell("diagnostics/title"_i18n, "", [] { brls::Application::pushActivity(new DiagnosticsScreen()); }));
}

// The sizes and the last backup, where the page shows them.
void SettingsPage::space()
{
    if (used)
        requests.send({ { "request", "space" } }, [this](const Json& event) {
            if (!failed(event))
                used->setDetailText(words::size(event["covers"].get<uint64_t>() + event["pages"].get<uint64_t>()));
        });
    if (fetchedSize)
        requests.send({ { "request", "downloads" } }, [this](const Json& event) {
            if (!failed(event))
                fetchedSize->setDetailText(words::size(event["bytes"]));
        });
    if (lastBackup)
        requests.send({ { "request", "automatic_backups" } }, [this](const Json& event) {
            if (event.value("event", "") == "error")
                return;
            const int64_t at       = event.value("at", int64_t(0));
            const std::string last = at > 0 ? brls::getStr("settings/backup_last", words::day(at), words::time(at)) : "settings/backup_none"_i18n;
            const std::string how  = event.contains("error") ? brls::getStr("settings/backup_failed", words::problem(event).title) + "\n" : "";
            lastBackup->setText(how + last + "\n" + "settings/backup_note"_i18n);
            core::log("automatic backups: " + std::string(at > 0 ? "made" : "none"));
        });
}

// The numbers of the categories to choose from, as in the lists for the user: those in none come first.
static std::vector<int64_t> numbersOf(const Json& all)
{
    std::vector<int64_t> ids = { categories::NONE };
    for (const Json& category : all)
        ids.push_back(category["id"]);
    return ids;
}

static std::vector<std::string> namesOf(const Json& all)
{
    std::vector<std::string> names = { "categories/default"_i18n };
    for (const Json& category : all)
        names.push_back(category["name"]);
    return names;
}

// For each of these: 0 asked if no other is chosen, 1 chosen, 2 left out.
static std::vector<int> statesOf(const std::string& key, const std::vector<int64_t>& ids)
{
    const Json only = settings::get(key + "_only", Json::array()), without = settings::get(key + "_not", Json::array());
    const auto has = [](const Json& list, int64_t id) { return std::find(list.begin(), list.end(), id) != list.end(); };
    std::vector<int> states;
    for (const int64_t id : ids)
        states.push_back(has(without, id) ? 2 : has(only, id) ? 1 : 0);
    return states;
}

void SettingsPage::sortCategories()
{
    requests.send({ { "request", "categories" } }, [this](const Json& event) {
        if (failed(event))
            return;
        all = event["categories"];
        if (categories)
            categories->setDetailText(all.empty() ? "" : std::to_string(all.size()));
        for (brls::View* row : { static_cast<brls::View*>(forNew), static_cast<brls::View*>(checked), static_cast<brls::View*>(fetched), static_cast<brls::View*>(spared), numbers, orders })
            if (row)
                row->setVisibility(all.empty() ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
        const std::vector<int64_t> ids       = numbersOf(all);
        const std::vector<std::string> names = namesOf(all);
        const auto at                        = std::find(ids.begin(), ids.end(), settings::get(categories::FOR_NEW, categories::ASK).get<int64_t>());
        if (forNew)
            forNew->setDetailText(at == ids.end() ? "categories/always_ask"_i18n : fitted(names[at - ids.begin()]));
        if (spared)
        {
            const Json chosen = settings::get(SPARED, Json::array());
            std::string kept;
            for (size_t i = 0; i < ids.size(); i++)
                if (std::find(chosen.begin(), chosen.end(), ids[i]) != chosen.end())
                    kept += (kept.empty() ? "" : ", ") + names[i];
            spared->setDetailText(kept.empty() ? "categories/none"_i18n : fitted(kept));
        }
        for (const auto& [row, key] : { std::pair { checked, UPDATE }, std::pair { fetched, NEW } })
        {
            if (!row)
                continue;
            const std::vector<int> states = statesOf(key, ids);
            std::string only, without;
            for (size_t i = 0; i < ids.size(); i++)
                if (states[i])
                    (states[i] == 1 ? only : without) += ((states[i] == 1 ? only : without).empty() ? "" : ", ") + names[i];
            row->setDetailText(fitted(without.empty() ? only.empty() ? "categories/all"_i18n : only
                    : only.empty()                    ? brls::getStr("categories/all_but", without)
                                                      : brls::getStr("categories/these_but", only, without)));
        }
    });
}

void SettingsPage::chooseForNew()
{
    std::vector<int64_t> ids       = numbersOf(all);
    std::vector<std::string> names = namesOf(all);
    ids.insert(ids.begin(), categories::ASK);
    names.insert(names.begin(), "categories/always_ask"_i18n);
    const auto at = std::find(ids.begin(), ids.end(), settings::get(categories::FOR_NEW, categories::ASK).get<int64_t>());
    popups::choose("categories/for_new"_i18n, names, at == ids.end() ? 0 : static_cast<int>(at - ids.begin()), [this, ids](int which) {
        settings::set(categories::FOR_NEW, ids[which]);
        sortCategories();
    });
}

void SettingsPage::chooseSpared()
{
    const std::vector<int64_t> ids = numbersOf(all);
    const Json now                 = settings::get(SPARED, Json::array());
    std::vector<bool> on;
    for (const int64_t id : ids)
        on.push_back(std::find(now.begin(), now.end(), id) != now.end());
    popups::chooseMany("categories/spared"_i18n, namesOf(all), on, [this, ids](const std::vector<bool>& on) {
        Json chosen = Json::array();
        for (size_t i = 0; i < ids.size(); i++)
            if (on[i])
                chosen.push_back(ids[i]);
        settings::set(SPARED, chosen);
        sortCategories();
    });
}

void SettingsPage::chooseWhich(const std::string& title, const std::string& key)
{
    const std::vector<int64_t> ids = numbersOf(all);
    popups::chooseStates(title, namesOf(all), statesOf(key, ids), [this, ids, key](const std::vector<int>& states) {
        Json only = Json::array(), without = Json::array();
        for (size_t i = 0; i < ids.size(); i++)
            if (states[i])
                (states[i] == 1 ? only : without).push_back(ids[i]);
        settings::set(key + "_only", only);
        settings::set(key + "_not", without);
        sortCategories();
    });
}
