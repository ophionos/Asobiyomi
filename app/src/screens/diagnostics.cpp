#include "diagnostics.hpp"

#include "../images.hpp"

using namespace brls::literals;

// As many lines as fit under each other at 720p.
static constexpr size_t LINES = 20;
static constexpr size_t WIDTH = 130;

// The first `count` characters, not cut inside one.
static std::string shorten(const std::string& text, size_t count)
{
    size_t end = 0;
    for (size_t i = 0; i < text.size(); i++)
    {
        const bool starts = (static_cast<unsigned char>(text[i]) & 0xC0) != 0x80;
        if (starts && count-- == 0)
            return text.substr(0, end);
        end = i + 1;
    }
    return text;
}

DiagnosticsScreen::DiagnosticsScreen(const std::string& autorun)
    : autorun(autorun)
{
}

void DiagnosticsScreen::onContentAvailable()
{
    if (autorun == "writes")
    {
        // Until the emulator is stopped (tools/run-emulator.sh).
        run("writes");
        return;
    }
    const auto quit = [] {
        core::log("autorun finished");
        brls::Application::quit();
    };
    if (autorun == "network")
    {
        run("live", quit);
        return;
    }
    if (!autorun.empty())
    {
        decode();
        run("offline", [this, quit] {
            run("endurance", [this, quit] {
                run("database", quit);
            });
        });
        return;
    }
    const auto button = [this](const std::string& label, brls::ControllerButton which, const std::string& test) {
        this->registerAction(label, which, [this, test](brls::View*) {
            this->run(test);
            return true;
        });
    };
    button("diagnostics/live"_i18n, brls::BUTTON_A, "live");
    button("diagnostics/offline"_i18n, brls::BUTTON_X, "offline");
    button("diagnostics/endurance"_i18n, brls::BUTTON_Y, "endurance");
    button("diagnostics/database"_i18n, brls::BUTTON_LB, "database");
    button("diagnostics/writes"_i18n, brls::BUTTON_RB, "writes");
    this->registerAction("diagnostics/decode"_i18n, brls::BUTTON_LT, [this](brls::View*) {
        this->decode();
        return true;
    });
}

void DiagnosticsScreen::show(const std::string& line)
{
    shown.push_back(shorten(line, WIDTH));
    if (shown.size() > LINES)
        shown.pop_front();
    std::string all;
    for (const std::string& text : shown)
        all += text + "\n";
    lines->setText(all);
}

void DiagnosticsScreen::decode()
{
    if (running)
        return;
    shown.clear();
    for (const std::string& result : images::timeDecoding())
    {
        core::log(result);
        show(result);
    }
}

void DiagnosticsScreen::run(const std::string& test, std::function<void()> then)
{
    if (running)
        return;
    shown.clear();
    lines->setText("");
    running = 0 != requests.send({ { "request", "diagnostics" }, { "test", test }, { "every", !autorun.empty() } }, [this, then](const core::Json& event) {
        if (event.value("event", "") == "line")
        {
            show(event.value("text", ""));
            return;
        }
        running = false;
        status->setText(event.value("ok", false) ? "diagnostics/passed"_i18n : "diagnostics/failed"_i18n);
        if (then)
            then();
    });
    status->setText(running ? "diagnostics/running"_i18n : "diagnostics/failed"_i18n);
}
