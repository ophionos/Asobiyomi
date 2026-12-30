// Asobiyomi's interface. Everything that isn't a screen is in the Rust core (docs/ARCHITECTURE.md).
#include <borealis.hpp>
#include <cstdlib>
#ifdef __SWITCH__
#include <switch.h>
#endif

#include "core.hpp"
#include "images.hpp"
#include "screens/diagnostics.hpp"
#include "screens/home.hpp"

using namespace brls::literals;

static std::string dataFolder()
{
#ifdef __SWITCH__
    return "sdmc:/switch/asobiyomi";
#else
    const char* dir = std::getenv("ASOBIYOMI_DIR");
    return dir ? dir : "asobiyomi-data";
#endif
}

// The console's own font, or ours where there is none: on a PC, and in an emulator without the console's firmware.
static void chooseFont()
{
#ifdef __SWITCH__
    PlFontData font;
    if (R_SUCCEEDED(plGetSharedFontByType(&font, PlSharedFontType_Standard)) && font.size > 0)
        return;
    const u32 v = hosversionGet();
    core::log(fmt::format("no fonts from system {}.{}.{}: using our own", HOSVER_MAJOR(v), HOSVER_MINOR(v), HOSVER_MICRO(v)));
#endif
    brls::FontLoader::USER_FONT_PATH = BRLS_ASSET("font/NotoSans-Regular.ttf");
}

#ifndef __SWITCH__
// A PC keyboard has arrows, Enter and Escape from borealis. These are the other buttons.
static void addKeys()
{
    brls::Application::getPlatform()->getInputManager()->getKeyboardKeyStateChanged()->subscribe([](brls::KeyState key) {
        static const std::unordered_map<int, brls::ControllerButton> buttons = {
            { brls::BRLS_KBD_KEY_EQUAL, brls::BUTTON_START },
            { brls::BRLS_KBD_KEY_MINUS, brls::BUTTON_BACK },
            { brls::BRLS_KBD_KEY_X, brls::BUTTON_X },
            { brls::BRLS_KBD_KEY_Y, brls::BUTTON_Y },
        };
        const auto found = buttons.find(key.key);
        if (key.pressed && found != buttons.end())
            brls::sync([button = found->second] { brls::Application::onControllerButtonPressed(button, false); });
    });
}
#endif

int main(int, char**)
{
    const bool coreRuns = core::start(dataFolder());

    // borealis's own warnings, in our log.
    brls::Logger::getLogEvent()->subscribe([](brls::Logger::TimePoint, brls::LogLevel level, std::string text) {
        if (level <= brls::LogLevel::LOG_WARNING)
            core::log("borealis: " + text);
    });

    if (!brls::Application::init())
    {
        core::log("FAILED borealis could not start");
        core::stop();
        return EXIT_FAILURE;
    }
    chooseFont();
    images::start();
    brls::Application::createWindow("home/title"_i18n);
    brls::Application::setGlobalQuit(true);
#ifndef __SWITCH__
    addKeys();
#endif

    // docs/TESTING.md: "tests" runs the diagnostics and quits, "writes" changes a database until it is killed, "network"
    // tries the sites through network.json's proxy, "start" quits as soon as the core has answered.
    std::string autorun;
    core::onCoreEvent([&autorun](const core::Json& event) {
        if (event.value("event", "") == "autorun")
            autorun = event.value("run", "");
    });
    brls::Application::pushActivity(new HomeScreen(coreRuns, [&autorun] {
        if (autorun == "start")
            brls::Application::quit();
        else if (!autorun.empty())
            brls::Application::pushActivity(new DiagnosticsScreen(autorun));
    }));

    core::Requests requests;
    brls::Application::getWindowFocusChangedEvent()->subscribe([&requests](bool inFront) {
        if (!inFront)
            requests.send({ { "request", "pause" } }, [](const core::Json&) {});
    });

    // borealis frees its screens and the window when the loop ends.
    while (brls::Application::mainLoop())
    {
        core::poll();
        images::poll();
    }
    core::log("interface closed");
    images::stop();
    core::stop();
    return EXIT_SUCCESS;
}
