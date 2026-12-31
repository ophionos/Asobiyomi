#include "app_update.hpp"

#include "../ui/leaving.hpp"

using namespace brls::literals;

// A release's notes are in Markdown. Its signs are for programs that show them larger or bold.
static std::string plain(const std::string& notes)
{
    std::string all;
    for (size_t from = 0; from < notes.size();)
    {
        const size_t end = std::min(notes.find('\n', from), notes.size());
        std::string line = notes.substr(from, end - from);
        from             = end + 1;
        if (!line.empty() && line.back() == '\r')
            line.pop_back();
        if (const size_t text = line.find_first_not_of('#'); text != 0 && text != std::string::npos && line[text] == ' ')
            line = line.substr(text + 1);
        else if (line.rfind("- ", 0) == 0 || line.rfind("* ", 0) == 0)
            line = "• " + line.substr(2);
        for (size_t at; (at = line.find("**")) != std::string::npos;)
            line.erase(at, 2);
        all += line + "\n";
    }
    return all;
}

AppUpdateScreen::AppUpdateScreen()
    : Screen("app_update/title"_i18n)
{
}

brls::View* AppUpdateScreen::content()
{
    return place = new Switcher(column(box));
}

void AppUpdateScreen::onContentAvailable()
{
    look();
}

void AppUpdateScreen::look()
{
    place->status()->loading();
    requests.send({ { "request", "look_for_app" } }, [this](const Json& event) {
        if (failed(event))
            return place->status()->error("app update", event, [this] { look(); });
        if (event["ready"].is_string())
            return ready(event["ready"]);
        if (event["new"].is_object())
            return offer(event);
        core::log("screen app update: nothing newer");
        place->status()->message("app_update/newest"_i18n, brls::getStr("app_update/this", event["version"].get<std::string>()));
    });
}

void AppUpdateScreen::offer(const Json& event)
{
    const Json& release = event["new"];
    version             = release["version"];
    box->clearViews();
    box->addView(heading(brls::getStr("app_update/available", version)));
    box->addView(cell("app_update/update"_i18n,
        brls::getStr("app_update/now", event["version"].get<std::string>(), words::size(release["size"].get<uint64_t>())), [this] { fetch(); }));
    auto* space = new brls::Box();
    space->setHeight(24);
    box->addView(space);
    paragraphs(box, plain(release["notes"]));
    core::log("screen app update: " + version);
    place->showContent();
}

void AppUpdateScreen::fetch()
{
    progress.clear();
    const auto show = [this](uint64_t done, uint64_t total) {
        const std::string now = brls::getStr("app_update/progress", words::size(done), words::size(total));
        // Only when it changes: showing it moves the focus.
        if (now != progress)
            place->status()->message(brls::getStr("app_update/fetching", version), progress = now, "hints/cancel"_i18n, [this] {
                requests.cancelAll();
                look();
            });
    };
    place->status()->loading();
    requests.send({ { "request", "fetch_app" } }, [this, show](const Json& event) {
        if (event["event"] == "part")
            return show(event["done"], event["total"]);
        if (!failed(event))
            return ready(event["version"]);
        if (event["error"] == "cancelled")
            return;
        if (event["error"] == "no_space")
        {
            core::log("app update: no space");
            return place->status()->message(
                brls::getStr("app_update/no_space", words::size(std::stoull(event["detail"].get<std::string>()))), "", "status/retry"_i18n, [this] { fetch(); });
        }
        place->status()->error("app update", event, [this] { look(); });
    });
}

void AppUpdateScreen::ready(const std::string& version)
{
    core::log("screen app update: ready");
    const bool can = leaving::canRestart();
    place->status()->message(brls::getStr("app_update/ready", version), can ? "app_update/restart_hint"_i18n : "app_update/close_hint"_i18n,
        can ? "app_update/restart"_i18n : "app_update/close"_i18n, [] { leaving::restart(); });
}
