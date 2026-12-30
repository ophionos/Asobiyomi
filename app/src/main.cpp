// Asobiyomi's interface. Everything that isn't a screen is in the Rust core (docs/ARCHITECTURE.md).
#include <borealis.hpp>
#include <cstdio>
#include <cstdlib>
#include <exception>
#ifdef __SWITCH__
#include <switch.h>
#endif

#include "core.hpp"
#include "images.hpp"
#include "screens/diagnostics.hpp"
#include "screens/main_screen.hpp"
#include "script.hpp"
#include "ui/button_bar.hpp"
#include "ui/picture.hpp"
#include "settings.hpp"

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

// Text in the console's own font, or ours where there is none: on a PC, and in an emulator without the console's firmware.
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
    brls::FontLoader::USER_ICON_PATH = BRLS_ASSET("font/buttons.ttf");
}

// The same for the pictures of the buttons, once the window is there.
static void chooseButtons()
{
#ifdef __SWITCH__
    PlFontData font;
    if (R_SUCCEEDED(plGetSharedFontByType(&font, PlSharedFontType_NintendoExt)) && font.size > 0)
        return;
    // Before borealis's icons, which use the same numbers for other pictures.
    NVGcontext* vg = brls::Application::getNVGContext();
    const int text = brls::Application::getFont(brls::FONT_REGULAR);
    nvgResetFallbackFontsId(vg, text);
    if (brls::Application::loadFontFromFile("buttons", BRLS_ASSET("font/buttons.ttf")))
        nvgAddFallbackFontId(vg, text, brls::Application::getFont("buttons"));
    nvgAddFallbackFontId(vg, text, brls::Application::getFont(brls::FONT_MATERIAL_ICONS));
#endif
}

static void chooseLook()
{
    brls::Theme light = brls::Theme::getLightTheme(), dark = brls::Theme::getDarkTheme();
    light.addColor("asobi/faint", nvgRGB(95, 95, 100));
    dark.addColor("asobi/faint", nvgRGB(175, 175, 182));
    // borealis's own are hardly readable: "Off", and a button that can't be used yet.
    light.addColor("brls/text_disabled", nvgRGB(112, 112, 116));
    dark.addColor("brls/text_disabled", nvgRGB(150, 150, 156));
    light.addColor("brls/button/primary_disabled_text", nvgRGB(120, 120, 128));
    dark.addColor("brls/button/primary_disabled_text", nvgRGB(165, 168, 170));
    light.addColor("asobi/line", nvgRGB(200, 200, 204));
    dark.addColor("asobi/line", nvgRGB(85, 85, 90));
    light.addColor("asobi/placeholder", nvgRGB(205, 205, 210));
    dark.addColor("asobi/placeholder", nvgRGB(62, 62, 67));
    // More room for covers.
    brls::getStyle().addMetric("brls/tab_frame/sidebar_width", 290);
    brls::getStyle().addMetric("brls/sidebar/padding_left", 40);
    brls::getStyle().addMetric("brls/sidebar/padding_right", 24);
    brls::getStyle().addMetric("brls/sidebar/padding_top", 20);
    brls::getStyle().addMetric("brls/sidebar/item_height", 74);
    brls::getStyle().addMetric("brls/applet_frame/header_height", 76);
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
            { brls::BRLS_KBD_KEY_Q, brls::BUTTON_LB },
            { brls::BRLS_KBD_KEY_E, brls::BUTTON_RB },
            { brls::BRLS_KBD_KEY_1, brls::BUTTON_LT },
            { brls::BRLS_KBD_KEY_3, brls::BUTTON_RT },
        };
        const auto found = buttons.find(key.key);
        if (key.pressed && found != buttons.end())
            brls::sync([button = found->second] { brls::Application::onControllerButtonPressed(button, false); });
    });
}
#endif

// An exception that nobody caught, and that main's loop could not get over.
static void leaveReport()
{
    std::string what = "unknown";
    try
    {
        if (const auto e = std::current_exception())
            std::rethrow_exception(e);
    }
    catch (const std::exception& e)
    {
        what = e.what();
    }
    catch (...)
    {
    }
    what = "Asobiyomi " APP_VERSION " ended by an exception: " + what + "\n";
    core::log("FAILED " + what);
    if (FILE* file = std::fopen((dataFolder() + "/crash.txt").c_str(), "w"))
    {
        std::fputs(what.c_str(), file);
        std::fclose(file);
    }
    std::abort();
}

// One frame. What goes wrong on one screen, such as an answer it didn't expect, must not end the app.
static bool frame()
{
    static int failures = 0;
    try
    {
        const bool more = brls::Application::mainLoop();
        images::poll();
        Picture::poll();
        script::poll();
        core::poll();
        failures = 0;
        return more;
    }
    catch (const std::exception& e)
    {
        core::log(std::string("FAILED on a screen: ") + e.what());
        // The same in every frame: there is no way on.
        if (++failures == 30)
            throw;
        return true;
    }
}

int main(int, char**)
{
    std::set_terminate(leaveReport);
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
    chooseLook();
    images::start();
    brls::Application::createWindow("app/title"_i18n);
    ButtonBar::use();
    chooseButtons();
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
    brls::Application::pushActivity(new MainScreen(coreRuns, [&autorun] {
        if (autorun == "start")
            brls::Application::quit();
        else if (!autorun.empty())
            brls::Application::pushActivity(new DiagnosticsScreen(autorun));
        script::start(dataFolder() + "/script");
    }));

    core::Requests requests;
    brls::Application::getWindowFocusChangedEvent()->subscribe([&requests](bool inFront) {
        if (!inFront)
            requests.send({ { "request", "pause" } }, [](const core::Json&) {});
    });

    // borealis frees its screens and the window when the loop ends.
    while (frame())
    {
    }
    core::log("interface closed");
    images::stop();
    settings::stop();
    core::stop();
    return EXIT_SUCCESS;
}
