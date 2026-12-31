#include "look.hpp"

#include <borealis.hpp>
#include <fstream>

#include "core.hpp"

namespace look
{

static brls::ThemeVariant consoles;

static void addColors()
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
}

// For reading at night: what is dark otherwise is black, and what lies on it darker than in the dark look.
static void blacken(bool on)
{
    struct Shade
    {
        const char* name;
        NVGcolor dark, black;
    };
    static const Shade SHADES[] = {
        { "brls/clear", nvgRGB(45, 45, 45), nvgRGB(0, 0, 0) },
        { "brls/background", nvgRGB(45, 45, 45), nvgRGB(0, 0, 0) },
        { "brls/sidebar/background", nvgRGB(50, 50, 50), nvgRGB(0, 0, 0) },
        { "brls/sidebar/separator", nvgRGB(81, 81, 81), nvgRGB(50, 50, 54) },
        { "brls/highlight/background", nvgRGB(31, 34, 39), nvgRGB(22, 24, 30) },
        { "brls/header/border", nvgRGB(78, 78, 78), nvgRGB(50, 50, 54) },
        { "brls/applet_frame/separator", nvgRGB(255, 255, 255), nvgRGB(110, 110, 116) },
        { "brls/text", nvgRGB(255, 255, 255), nvgRGB(225, 225, 228) },
        { "brls/button/default_enabled_background", nvgRGB(80, 80, 80), nvgRGB(42, 42, 46) },
        { "brls/button/default_disabled_background", nvgRGB(80, 80, 80), nvgRGB(42, 42, 46) },
        { "brls/button/primary_disabled_background", nvgRGB(83, 87, 86), nvgRGB(46, 48, 50) },
        { "asobi/line", nvgRGB(85, 85, 90), nvgRGB(50, 50, 54) },
        { "asobi/placeholder", nvgRGB(62, 62, 67), nvgRGB(30, 30, 34) },
    };
    brls::Theme dark = brls::Theme::getDarkTheme();
    for (const Shade& shade : SHADES)
        dark.addColor(shade.name, on ? shade.black : shade.dark);
}

void start(const std::string& folder)
{
    consoles = brls::Application::getThemeVariant();
    addColors();
    std::ifstream file(folder + "/settings.json");
    const core::Json all = core::Json::parse(file, nullptr, false);
    int chosen           = AsConsole;
    if (all.is_object() && all.contains("values") && all["values"].is_object())
        if (const auto look = all["values"].find("look"); look != all["values"].end() && look->is_number_integer())
            chosen = look->get<int>();
    use(chosen);
}

void use(int look)
{
    static const char* NAMES[] = { "as the console", "light", "dark", "black" };
    if (look < AsConsole || look > Black)
        look = AsConsole;
    blacken(look == Black);
    brls::Application::getPlatform()->setThemeVariant(look == AsConsole ? consoles
            : look == Light                                             ? brls::ThemeVariant::LIGHT
                                                                        : brls::ThemeVariant::DARK);
    core::log(std::string("look: ") + NAMES[look]);
}

} // namespace look
