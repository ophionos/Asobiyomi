// Asobiyomi's interface. Everything that isn't a screen is in the Rust core (docs/ARCHITECTURE.md).
#include <borealis.hpp>
#include <cstdio>
#include <cstdlib>
#include <exception>
#ifdef __SWITCH__
#include <switch.h>
extern "C" void asobi_give_up(const char* why); // switch/crash.c
#elif defined(__GLFW__)
#include <GLFW/glfw3.h>
#endif

#include "core.hpp"
#include "images.hpp"
#include "letters.hpp"
#include "screens/diagnostics.hpp"
#include "screens/main_screen.hpp"
#include "script.hpp"
#include "ui/button_bar.hpp"
#include "ui/leaving.hpp"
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
    // One accent for all that is chosen or has the focus. borealis has blue tabs with a cyan focus, or mint ones in the dark.
    const auto accent = [](brls::Theme& theme, NVGcolor color, NVGcolor text, NVGcolor glow) {
        for (const char* name : { "brls/accent", "brls/sidebar/active_item", "brls/highlight/color1", "brls/button/primary_enabled_background",
                 "brls/button/highlight_enabled_text", "brls/button/highlight_disabled_text", "brls/list/listItem_value_color",
                 "brls/slider/line_filled" })
            theme.addColor(name, color);
        theme.addColor("brls/button/primary_enabled_text", text);
        theme.addColor("brls/highlight/color2", glow); // runs around the focus
        color.a = 0.15f;
        theme.addColor("brls/click_pulse", color);
    };
    accent(light, nvgRGB(49, 79, 235), nvgRGB(255, 255, 255), nvgRGB(120, 160, 255));
    accent(dark, nvgRGB(122, 162, 255), nvgRGB(25, 28, 40), nvgRGB(190, 212, 255));
    // Around the main button, so that a focus of the same color can be told from it.
    brls::getStyle().addMetric("brls/button/primary_highlight_padding", 4);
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
#ifdef __GLFW__
    // borealis looks at the mouse once a frame. Without this, a click that is shorter than a slow frame is lost.
    glfwSetInputMode(glfwGetCurrentContext(), GLFW_STICKY_MOUSE_BUTTONS, GLFW_TRUE);
#endif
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
    core::log("FAILED an exception: " + what);
#ifdef __SWITCH__
    asobi_give_up(("an exception: " + what).c_str());
#else
    if (FILE* file = std::fopen((dataFolder() + "/crash.txt").c_str(), "w"))
    {
        std::fputs(("Asobiyomi " APP_VERSION " gave up: an exception: " + what + "\n").c_str(), file);
        std::fclose(file);
    }
#endif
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
    letters::chooseFont();
    chooseLook();
    images::start();
    brls::Application::createWindow("app/title"_i18n);
    ButtonBar::use();
    letters::addFonts();
    leaving::usePlus();
#ifndef __SWITCH__
    addKeys();
#endif

    // docs/TESTING.md: "tests" runs the diagnostics and quits, "writes" changes a database until it is killed, "network"
    // tries the sites through network.json's proxy, "start" quits as soon as the core has answered,
    // "abort" and "fill" must leave a crash.txt.
    std::string autorun;
    const core::News told("autorun", [&autorun](const core::Json& event) { autorun = event.value("run", ""); });
    brls::Application::pushActivity(new MainScreen(coreRuns, [&autorun] {
        if (autorun == "start")
            brls::Application::quit();
        else if (autorun == "abort")
            std::abort();
        else if (autorun == "fill")
            // Past our own budget for pictures, until the graphics chip's part gives up.
            for (const std::vector<uint8_t> pixels(2048 * 2048 * 4);;)
                nvgCreateImageRGBA(brls::Application::getNVGContext(), 2048, 2048, 0, pixels.data());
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
#ifdef __SWITCH__
    // Lets go of the app's own file, which the core replaces when an update waits.
    romfsExit();
#endif
    core::stop();
    leaving::startNext();
    return EXIT_SUCCESS;
}
