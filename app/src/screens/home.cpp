#include "home.hpp"

#include "diagnostics.hpp"

using namespace brls::literals;

HomeScreen::HomeScreen(bool coreRuns, std::function<void()> ready)
    : coreRuns(coreRuns)
    , ready(std::move(ready))
{
}

void HomeScreen::onContentAvailable()
{
    // Hidden: it isn't in the bar at the bottom (docs/TESTING.md).
    this->registerAction(
        "diagnostics/title"_i18n, brls::BUTTON_BACK, [](brls::View*) {
            brls::Application::pushActivity(new DiagnosticsScreen(false));
            return true;
        },
        true);

    const bool sent = coreRuns && requests.send({ { "request", "ping" } }, [this](const core::Json& event) {
        const std::string version = event.value("version", "");
        this->status->setText(brls::getStr("home/ready", version));
        core::log("home shows core version " + version);
        if (this->ready)
            this->ready();
    });
    if (!sent)
        this->status->setText("home/core_failed"_i18n);
}
