#include "main_screen.hpp"

#include <set>

#include "../incognito.hpp"
#include "../settings.hpp"
#include "../ui/leaving.hpp"
#include "browse.hpp"
#include "diagnostics.hpp"
#include "extensions.hpp"
#include "history.hpp"
#include "library.hpp"
#include "new_chapters.hpp"
#include "settings_tab.hpp"

#ifdef __SWITCH__
#include <switch.h>
#endif

using namespace brls::literals;

static MainScreen* shown = nullptr;

MainScreen::MainScreen(bool coreRuns, std::function<void()> ready)
    : coreRuns(coreRuns)
    , ready(std::move(ready))
{
    shown = this;
}

MainScreen::~MainScreen()
{
    shown = nullptr;
}

brls::View* MainScreen::createContentView()
{
    status = new StatusView();
    place  = new brls::Box(brls::Axis::COLUMN);
    place->addView(status);
    auto* frame = new brls::AppletFrame(place);
    frame->setTitle("app/title"_i18n);
    status->loading();
    return frame;
}

void MainScreen::takeB()
{
    // There is no screen before this one. borealis would ask with a dialog of its own.
    registerAction(
        "hints/back"_i18n, brls::BUTTON_B, [](brls::View*) {
            leaving::ask();
            return true;
        },
        false, false, brls::SOUND_BACK);
}

void MainScreen::onContentAvailable()
{
    takeB();
    const bool sent = coreRuns && 0 != requests.send({ { "request", "ping" } }, [this](const Json& event) {
        core::log("interface ready, core version " + event.value("version", ""));
        const std::string library = event.value("library", "ok");
        const std::string last    = event.value("last_run", "ok");
        const bool little         = event.value("little_memory", false);
        incognito::load();
        settings::load([this, library, last, little] {
            addTabs();
            count();
            hear();
            if (settings::get("update_at_start", false).get<bool>())
                requests.send({ { "request", "update_library" } }, complain);
            // Its database could not be used (docs/specs/library.md).
            if (library != "ok")
                popups::inform(brls::getStr("app/library_" + library));
            else if (last == "crashed")
                popups::inform("app/crashed"_i18n);
            else if (last == "early")
                popups::ask("app/crashed_often"_i18n, "app/reset"_i18n, [] {
                    settings::reset();
                    sayOnlyDownloaded();
                    refreshTab();
                });
            else if (little)
                popups::inform("app/little_memory"_i18n);
            if (ready)
                ready();
        });
    });
    if (!sent)
        status->message("app/core_failed"_i18n, "app/core_failed_hint"_i18n);
}

void MainScreen::addTabs()
{
    tabs = new brls::TabFrame();
    const auto add = [this](const std::string& label, std::function<Tab*()> make) {
        tabs->addTab(label, [this, make]() -> brls::View* {
            // The frame has just deleted the tab before.
            tab = make();
            return tab;
        });
    };
    add("app/library"_i18n, [] { return new LibraryTab(); });
    add("app/new"_i18n, [] { return new NewTab(); });
    add("app/history"_i18n, [] { return new HistoryTab(); });
    add("app/browse"_i18n, [] { return new BrowseTab(); });
    add("app/extensions"_i18n, [] { return new ExtensionsTab(); });
    add("app/settings"_i18n, [] { return new SettingsTab(); });
    tabs->setGrow(1);
    hidden   = line("app/incognito"_i18n);
    narrowed = line("app/only_downloaded"_i18n);
    sayIncognito();
    sayOnlyDownloaded();
    place->addView(tabs);
    brls::Application::giveFocus(tabs->getDefaultFocus());
    place->removeView(status);
    status = nullptr;
}

// Over all tabs, so that nobody forgets it.
brls::Box* MainScreen::line(const std::string& words)
{
    brls::Theme theme = brls::Application::getTheme();
    auto* line        = new brls::Box();
    line->setBackgroundColor(theme["brls/accent"]);
    line->setJustifyContent(brls::JustifyContent::CENTER);
    line->setPadding(8, 0, 6, 0);
    auto* text = new brls::Label();
    text->setText(words);
    text->setFontSize(18);
    text->setTextColor(theme["brls/button/primary_enabled_text"]);
    line->addView(text);
    place->addView(line);
    return line;
}

void MainScreen::stayAwake(const std::string& who, bool on)
{
    static std::set<std::string> all;
    const bool before = !all.empty();
    on ? void(all.insert(who)) : void(all.erase(who));
    if (on == before || before == !all.empty())
        return;
    core::log(on ? "staying awake" : "may sleep again");
#ifdef __SWITCH__
    appletSetAutoSleepDisabled(on);
#endif
}

void MainScreen::hear()
{
    downloads = std::make_unique<core::News>("downloads", [this](const Json& event) {
        stayAwake("downloads", event.contains("chapter"));
        // Once for each reason. Without a network there is nothing to do about it, and it goes on by itself.
        const std::string why = event.contains("stuck") ? event["stuck"].value("error", "") : "";
        if (why != std::exchange(stuck, why) && !why.empty() && why != "offline")
            popups::message(words::problem(event["stuck"]).title);
    });
    update = std::make_unique<core::News>("update", [](const Json& event) {
        const bool updating = event["running"];
        stayAwake("update", updating);
        if (updating)
            return;
        count();
        if (event.contains("stuck"))
        {
            if (!event["by_itself"])
                popups::message(words::problem(event["stuck"]).title);
            return;
        }
        // Not when the user stopped it.
        if (event["done"] != event["total"])
            return;
        // Nobody waits for one that the app started, perhaps in the middle of a page.
        if (event["by_itself"] && event["new"] == 0)
            return;
        std::string text = words::amount("new/found", event["new"]);
        if (event["skipped"] != 0)
            text += " " + words::amount("new/skipped", event["skipped"]);
        if (event["failed"] != 0)
            text += " " + words::amount("new/failed", event["failed"]);
        popups::message(text);
        refreshTab();
    });
}

void MainScreen::onResume()
{
    if (tab)
        tab->refresh();
    count();
}

void MainScreen::showCount(Name tab, int count)
{
    brls::Label*& number = numbers[tab];
    if (!number)
    {
        if (count == 0)
            return;
        // At the end of the tab's label. As the number of unread chapters in the library.
        brls::Theme theme = brls::Application::getTheme();
        auto* box         = new brls::Box();
        box->setBackgroundColor(theme["brls/accent"]);
        box->setCornerRadius(5);
        box->setPadding(3, 8, 1, 8); // letters sit high in their line
        box->setAlignSelf(brls::AlignSelf::CENTER);
        box->setMarginRight(12);
        number = new brls::Label();
        number->setFontSize(18);
        number->setSingleLine(true);
        number->setTextColor(theme["brls/button/primary_enabled_text"]);
        box->addView(number);
        static_cast<brls::Sidebar*>(tabs->getView("brls/tab_frame/sidebar"))->getItem(tab)->addView(box);
    }
    number->setText(count > 999 ? "999+" : std::to_string(count));
    number->getParent()->setVisibility(count == 0 ? brls::Visibility::GONE : brls::Visibility::VISIBLE);
}

void MainScreen::count()
{
    if (!shown || !shown->tabs)
        return;
    shown->requests.send({ { "request", "counts" } }, [](const Json& event) {
        if (failed(event) || !shown)
            return;
        const int fresh = event["new"], updates = event["extensions"];
        core::log(fmt::format("on the tabs: {} new chapters, {} updates", fresh, updates));
        shown->showCount(New, fresh);
        shown->showCount(Extensions, updates);
    });
}

void MainScreen::refreshTab()
{
    if (shown && shown->tab)
        shown->tab->refresh();
}

void MainScreen::sayIncognito()
{
    if (shown && shown->hidden)
        shown->hidden->setVisibility(incognito::on() ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
}

void MainScreen::showOnlyDownloaded(bool on)
{
    settings::set("downloaded_only", on);
    core::log(on ? "only downloaded: on" : "only downloaded: off");
    sayOnlyDownloaded();
}

void MainScreen::sayOnlyDownloaded()
{
    if (shown && shown->narrowed)
        shown->narrowed->setVisibility(settings::downloadedOnly() ? brls::Visibility::VISIBLE : brls::Visibility::GONE);
}

void MainScreen::rebuild(Name tab)
{
    if (!shown || !shown->tabs)
        return;
    brls::View* frame = shown->createContentView();
    // The focus moves to the new tabs, before the old ones go.
    shown->addTabs();
    shown->setContentView(frame);
    frame->willAppear(true);
    shown->takeB();
    go(tab);
    core::log("first screen: made anew");
}

void MainScreen::go(Name tab)
{
    if (shown && shown->tabs)
        shown->tabs->focusTab(tab);
}
