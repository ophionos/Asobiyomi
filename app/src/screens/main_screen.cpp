#include "main_screen.hpp"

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
        settings::load([this, library, last, little] {
            addTabs();
            hear();
            if (settings::get("update_at_start", false).get<bool>())
                requests.send({ { "request", "update_library" } }, complain);
            // Its database could not be used (docs/specs/library.md).
            if (library != "ok")
                popups::inform(brls::getStr("app/library_" + library));
            else if (last == "crashed")
                popups::inform("app/crashed"_i18n);
            else if (last == "early")
                popups::ask("app/crashed_often"_i18n, "app/reset"_i18n, [] { settings::reset(); });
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
    brls::Theme theme = brls::Application::getTheme();
    // Over all tabs, so that nobody forgets it.
    hidden = new brls::Box();
    hidden->setBackgroundColor(theme["brls/accent"]);
    hidden->setJustifyContent(brls::JustifyContent::CENTER);
    hidden->setPadding(8, 0, 6, 0);
    auto* text = new brls::Label();
    text->setText("app/incognito"_i18n);
    text->setFontSize(18);
    text->setTextColor(theme["brls/button/primary_enabled_text"]);
    hidden->addView(text);
    place->addView(hidden);
    sayIncognito();
    place->addView(tabs);
    brls::Application::giveFocus(tabs->getDefaultFocus());
    place->removeView(status);
    status = nullptr;
}

// While something is fetched, the console must not fall asleep by itself. Its power button still works.
static void stayAwake(bool on)
{
    static bool now = false;
    if (on == std::exchange(now, on))
        return;
    core::log(on ? "staying awake" : "may sleep again");
#ifdef __SWITCH__
    appletSetAutoSleepDisabled(on);
#endif
}

void MainScreen::hear()
{
    static bool fetching = false, updating = false;
    downloads = std::make_unique<core::News>("downloads", [this](const Json& event) {
        fetching = event.contains("chapter");
        stayAwake(fetching || updating);
        // Once for each reason. Without a network there is nothing to do about it, and it goes on by itself.
        const std::string why = event.contains("stuck") ? event["stuck"].value("error", "") : "";
        if (why != std::exchange(stuck, why) && !why.empty() && why != "offline")
            popups::message(words::problem(event["stuck"]).title);
    });
    update = std::make_unique<core::News>("update", [](const Json& event) {
        updating = event["running"];
        stayAwake(fetching || updating);
        if (updating)
            return;
        if (event.contains("stuck"))
            return popups::message(words::problem(event["stuck"]).title);
        // Not when the user stopped it.
        if (event["done"] != event["total"])
            return;
        std::string text = words::amount("new/found", event["new"]);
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
