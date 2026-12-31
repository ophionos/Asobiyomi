#include "main_screen.hpp"

#include "../settings.hpp"
#include "browse.hpp"
#include "diagnostics.hpp"
#include "extensions.hpp"
#include "history.hpp"
#include "library.hpp"
#include "settings_tab.hpp"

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

void MainScreen::onContentAvailable()
{
    const bool sent = coreRuns && 0 != requests.send({ { "request", "ping" } }, [this](const Json& event) {
        core::log("interface ready, core version " + event.value("version", ""));
        const std::string library = event.value("library", "ok");
        const std::string last    = event.value("last_run", "ok");
        const bool little         = event.value("little_memory", false);
        settings::load([this, library, last, little] {
            addTabs();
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
    add("app/history"_i18n, [] { return new HistoryTab(); });
    add("app/browse"_i18n, [] { return new BrowseTab(); });
    add("app/extensions"_i18n, [] { return new ExtensionsTab(); });
    add("app/settings"_i18n, [] { return new SettingsTab(); });
    tabs->setGrow(1);
    place->addView(tabs);
    brls::Application::giveFocus(tabs->getDefaultFocus());
    place->removeView(status);
    status = nullptr;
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

void MainScreen::go(Name tab)
{
    if (shown && shown->tabs)
        shown->tabs->focusTab(tab);
}
